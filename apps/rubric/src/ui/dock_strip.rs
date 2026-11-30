//! Dock strips (left/right/bottom) with tab bars, split dividers, recursive splits.

use crate::domain::panel::{DockedPanel, DockLocation, PanelId, PanelLayout, SplitOrientation, SplitTree};
use crate::domain::workspace::{PanelId as WorkspacePanelId, Region};
use crate::ui::panel_manager::PanelManager;
use egui::{Ui, Vec2, Sense, Response, Color32};

/// Minimum panel sizes (NFR-08).
pub const MIN_PANEL_WIDTH: f32 = 200.0;
pub const MIN_PANEL_HEIGHT: f32 = 150.0;
/// Maximum split tree depth.
pub const MAX_SPLIT_DEPTH: u32 = 4;

/// Render a vertical dock strip (left or right) using the PanelLayout's recursive split tree.
pub fn render_vertical_strip(
    ui: &mut Ui,
    manager: &mut PanelManager,
    region: Region,
    _ctx: &egui::Context,
) {
    let layout = &manager.panel_layout;
    let strips = match region {
        Region::Left => &layout.left,
        Region::Right => &layout.right,
        Region::Bottom => &layout.bottom,
    };

    if strips.is_empty() {
        return;
    }

    ui.vertical(|ui| {
        // Render each docked panel in the strip
        for docked in strips {
            if !docked.visible {
                continue;
            }
            render_docked_panel(ui, manager, docked, true);
        }
    });
}

/// Render the horizontal bottom strip using PanelLayout.
pub fn render_bottom_strip(ui: &mut Ui, manager: &mut PanelManager) {
    let layout = &manager.panel_layout;
    let strips = &layout.bottom;

    if strips.is_empty() {
        return;
    }

    ui.horizontal(|ui| {
        for docked in strips {
            if !docked.visible {
                continue;
            }
            render_docked_panel(ui, manager, docked, false);
        }
    });
}

/// Render a single docked panel, handling tab groups and recursive splits.
fn render_docked_panel(
    ui: &mut Ui,
    manager: &mut PanelManager,
    docked: &DockedPanel,
    is_vertical: bool,
) {
    // If this panel has a split tree, render it recursively
    if let Some(split_tree) = &docked.split_tree {
        render_split_tree(ui, manager, split_tree, is_vertical, 0);
        return;
    }

    // If this panel has tab_order, render tabs
    if docked.tab_order.len() > 1 {
        ui.horizontal(|ui| {
            for (idx, panel_id) in docked.tab_order.iter().enumerate() {
                let selected = manager.workspace.open.contains(panel_id)
                    && manager.focused_panel.as_ref() == Some(panel_id);
                let label = panel_id.to_string();
                let response = ui.selectable_label(selected, label);
                if response.clicked() {
                    manager.focused_panel = Some(panel_id.clone());
                }
            }
            ui.separator();
        });
    }

    // Render the active panel content
    let active_panel = docked.tab_order.first().or(Some(&docked.id));
    if let Some(panel_id) = active_panel {
        if manager.workspace.open.contains(panel_id) {
            ui.group(|ui| {
                ui.set_min_width(if is_vertical { MIN_PANEL_WIDTH } else { ui.available_width() });
                ui.set_min_height(if is_vertical { MIN_PANEL_HEIGHT } else { ui.available_height() });
                ui.label(panel_id.to_string());
                // Actual panel content rendering would go here
            });
        }
    }
}

/// Recursively render a SplitTree.
fn render_split_tree(
    ui: &mut Ui,
    manager: &mut PanelManager,
    tree: &SplitTree,
    is_vertical: bool,
    depth: u32,
) {
    if depth >= MAX_SPLIT_DEPTH {
        // Render as simple leaf when max depth reached
        if let SplitTree::Leaf(panel_id) = tree {
            if manager.workspace.open.contains(panel_id) {
                ui.group(|ui| {
                    ui.set_min_width(MIN_PANEL_WIDTH);
                    ui.set_min_height(MIN_PANEL_HEIGHT);
                    ui.label(panel_id.to_string());
                });
            }
        }
        return;
    }

    match tree {
        SplitTree::Leaf(panel_id) => {
            if manager.workspace.open.contains(panel_id) {
                ui.group(|ui| {
                    ui.set_min_width(MIN_PANEL_WIDTH);
                    ui.set_min_height(MIN_PANEL_HEIGHT);
                    ui.label(panel_id.to_string());
                });
            }
        }
        SplitTree::Split {
            orientation,
            ratio,
            children,
        } => {
            let child_orientation = match orientation {
                SplitOrientation::Horizontal => true, // horizontal split = vertical layout
                SplitOrientation::Vertical => false,  // vertical split = horizontal layout
            };

            // Ensure minimum sizes
            let total_size = if is_vertical { ui.available_height() } else { ui.available_width() };
            let min_size = MIN_PANEL_WIDTH.min(MIN_PANEL_HEIGHT);
            let total_available = ui.available_width().max(ui.available_height());
            let min_child = min_size.max(total_available * 0.05); // 5% minimum

            if is_vertical {
                ui.vertical(|ui| {
                    let left_ratio = ratio.clamp(0.05, 0.95);
                    let right_ratio = 1.0 - left_ratio;

                    // Render first child
                    if let Some(rect) = ui.allocate_ui_with_layout(
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| render_split_tree(ui, manager, &children[0], true, depth + 1),
                    ).0.rect.clone() {
                        // Draw divider
                        let divider_rect = egui::Rect::from_min_size(
                            egui::Pos2::new(rect.min.x, rect.max.y),
                            egui::Vec2::new(ui.available_width(), 4.0),
                        );
                        let divider_response = ui.interact(
                            divider_rect,
                            ui.auto_id_with("split_divider"),
                            Sense::drag(),
                        );
                        if divider_response.dragged() {
                            // TODO: Update ratio based on drag
                        }
                        if divider_response.hovered() {
                            ui.painter().rect_filled(divider_rect, 0.0, ui.style().visuals.widgets.hovered.bg_fill);
                        } else {
                            ui.painter().rect_filled(divider_rect, 0.0, ui.style().visuals.widgets.inactive.bg_fill);
                        }
                    }

                    // Render second child
                    render_split_tree(ui, manager, &children[1], true, depth + 1);
                });
            } else {
                ui.horizontal(|ui| {
                    let left_ratio = ratio.clamp(0.05, 0.95);
                    let right_ratio = 1.0 - left_ratio;

                    // Render first child
                    let left_width = (ui.available_width() * left_ratio).max(MIN_PANEL_WIDTH);
                    ui.allocate_ui(egui::Vec2::new(left_width, ui.available_height()), |ui| {
                        render_split_tree(ui, manager, &children[0], false, depth + 1);
                    });

                    // Draw divider
                    let divider_rect = ui.allocate_ui(egui::Vec2::new(4.0, ui.available_height()), |ui| {
                        ui.allocate_space(ui.available_size());
                    }).0.rect;
                    let divider_response = ui.interact(
                        divider_rect,
                        ui.auto_id_with("split_divider"),
                        Sense::drag(),
                    );
                    if divider_response.dragged() {
                        // TODO: Update ratio based on drag
                    }
                    if divider_response.hovered() {
                        ui.painter().rect_filled(divider_rect, 0.0, ui.style().visuals.widgets.hovered.bg_fill);
                    } else {
                        ui.painter().rect_filled(divider_rect, 0.0, ui.style().visuals.widgets.inactive.bg_fill);
                    }

                    // Render second child
                    render_split_tree(ui, manager, &children[1], false, depth + 1);
                });
            }
        }
    }
}

/// Draggable split divider helper. Returns new ratio if dragged.
pub fn split_divider(ui: &mut Ui, vertical: bool, ratio: &mut f32) {
    let id = ui.scope_id().with("split_divider");
    let (rect, response) = ui.allocate_exact_size(
        if vertical {
            Vec2::new(6.0, ui.available_height())
        } else {
            Vec2::new(ui.available_width(), 6.0)
        },
        egui::Sense::drag(),
    );
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let total = if vertical {
                ui.available_width() + rect.width()
            } else {
                ui.available_height() + rect.height()
            };
            let progress = if vertical {
                (pos.x - rect.min.x).max(0.0).min(total)
            } else {
                (pos.y - rect.min.y).max(0.0).min(total)
            };
            *ratio = (progress / total).clamp(0.05, 0.95);
        }
    }
    // Visual feedback
    let color = if response.hovered() || response.dragged() {
        Color32::from_rgb(100, 150, 255)
    } else {
        Color32::from_gray(80)
    };
    ui.painter().rect_filled(rect, 0.0, color);
}

/// Render the horizontal bottom strip.
pub fn render_bottom_strip(ui: &mut Ui, manager: &mut PanelManager) {
    let panels: Vec<PanelId> = manager
        .workspace
        .open
        .iter()
        .filter(|p| manager.workspace.region.get(p).cloned() == Some(Region::Bottom))
        .cloned()
        .collect();

    if panels.is_empty() {
        return;
    }

    ui.horizontal(|ui| {
        if panels.len() > 1 {
            ui.vertical(|ui| {
                for p in &panels {
                    let _ = ui.selectable_label(false, p.to_string());
                }
            });
            ui.separator();
        }
        for p in &panels {
            ui.group(|ui| {
                ui.label(p.to_string());
            });
        }
        let _ = (manager, MIN_PANEL_WIDTH, MIN_PANEL_HEIGHT, Vec2::ZERO);
    });
}

/// Draggable split divider helper. Returns new ratio if dragged.
pub fn split_divider(ui: &mut Ui, vertical: bool, ratio: &mut f32) {
    let id = ui.scope_id().with("split_divider");
    let (rect, response) = ui.allocate_exact_size(
        if vertical {
            Vec2::new(6.0, ui.available_height())
        } else {
            Vec2::new(ui.available_width(), 6.0)
        },
        egui::Sense::drag(),
    );
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let total = if vertical {
                ui.available_width() + rect.width()
            } else {
                ui.available_height() + rect.height()
            };
            if total > 0.0 {
                let frac = if vertical {
                    pos.x / total
                } else {
                    pos.y / total
                };
                *ratio = frac.clamp(0.2, 0.8);
            }
        }
    }
    let _ = id;
    ui.painter()
        .rect_filled(rect, 0.0, ui.visuals().widgets.inactive.bg_fill);
}

/// Recursive split rendering placeholder (depth-limited).
pub fn render_split_tree(ui: &mut Ui, _manager: &mut PanelManager, depth: u8) {
    if depth > 4 {
        ui.label("Max split depth reached");
        return;
    }
    ui.label("split pane");
}
