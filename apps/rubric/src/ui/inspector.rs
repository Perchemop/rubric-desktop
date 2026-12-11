//! Inspector: properties, comments, measurement display and settings.

use uuid::Uuid;

use cpui::{Align, Collapsible, Color, Combobox, NumberInput, Select, Slider, TextInput, Ui};

use crate::domain::{
    action::EditorAction,
    markup_geometry::MarkupGeometry,
    session::{StatusKind, UiState},
    style::{Color as DomainColor, DashPattern, FillMode},
    takeoff::{ConditionKind, TakeoffCondition},
    units::{MeasureKind, MeasureUnit, MAX_PRECISION},
    BatesCorner, LayerError, MarkupKind, Project, ReviewStatus, Scale, StampPreset,
    MAX_BATES_DIGITS, MAX_BATES_START, MIN_BATES_DIGITS,
};
use crate::ui::icon_button::{eye_button, lock_button, triangle_button, TriangleDir};

/// Convert domain Color (u8 0-255) to cpui Color (f32 0.0-1.0)
fn domain_to_cpui(c: DomainColor) -> Color {
    Color {
        r: c.r as f32 / 255.0,
        g: c.g as f32 / 255.0,
        b: c.b as f32 / 255.0,
        a: c.a as f32 / 255.0,
    }
}

/// Convert cpui Color (f32 0.0-1.0) to domain Color (u8 0-255)
fn cpui_to_domain(c: Color) -> DomainColor {
    DomainColor {
        r: (c.r * 255.0).round() as u8,
        g: (c.g * 255.0).round() as u8,
        b: (c.b * 255.0).round() as u8,
        a: (c.a * 255.0).round() as u8,
    }
}

/// Whether two scales describe the same mapping, within float tolerance.
fn same_scale(a: Scale, b: Scale) -> bool {
    a.unit == b.unit && (a.units_per_point - b.units_per_point).abs() < 1e-9
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum InspectorMode {
    Properties,
    Settings,
}

pub(crate) fn draw_inspector(
    ui: &mut Ui,
    project: &mut Project,
    ui_state: &mut UiState,
    comment_text: &mut String,
) -> bool {
    let mut committed = false;

    // Context-sensitive inspector (UI redesign T2): the former five-tab strip
    // is gone. Sections appear based on what is selected — markups show
    // Properties (+ Measurement for measures) and Comments; with nothing
    // selected the Project/Document settings take the panel. The mode field
    // is now derived, not user-picked.
    ui_state.inspector_mode = if ui_state.selected.is_empty() {
        InspectorMode::Settings
    } else {
        InspectorMode::Properties
    };

    ui.heading("Inspector");
    ui.separator();

    // Status legend (spec F-305): one row per status with swatch + label + count.
    ui.collapsible("Status legend")
        .default_open(true)
        .children(|ui| {
            let mut counts = [0usize; ReviewStatus::ALL.len()];
            if let Some(doc) = project.active() {
                for m in &doc.markups {
                    for (i, s) in ReviewStatus::ALL.iter().enumerate() {
                        if m.status == *s {
                            counts[i] += 1;
                        }
                    }
                }
            }
            for (i, s) in ReviewStatus::ALL.iter().enumerate() {
                ui.row().children(|ui| {
                    let resp = ui.canvas(12.0, 12.0).paint(|p| {
                        let center = (6.0, 6.0);
                        p.circle(center, 5.0, domain_to_cpui(s.color()));
                    });
                    ui.text(s.label());
                    ui.row().justify_end().w_fill().children(|ui| {
                        ui.text(counts[i].to_string()).text_sm().muted();
                    });
                });
            }
        });

    if project.active().is_none() {
        ui.text("No active document.").text_sm().muted();
        return false;
    }

    // Layers panel (compact section). Always available.
    ui.collapsible("Layers").default_open(true).children(|ui| {
        if ui.button("Add layer").clicked() {
            if let Some(doc) = project.active_mut() {
                doc.add_layer("");
                committed = true;
                ui_state.set_status(StatusKind::Success, "Layer added");
            }
        }
        let layer_ids: Vec<Uuid> = project
            .active()
            .map(|d| d.layers.iter().map(|l| l.id).collect())
            .unwrap_or_default();
        let default_id = project
            .active()
            .map(|d| d.default_layer_id())
            .unwrap_or_default();
        for id in layer_ids {
            let layer = project.active().and_then(|d| d.layer(id).cloned());
            let Some(layer) = layer else {
                continue;
            };
            let is_default = id == default_id;
            ui.row().children(|ui| {
                let visible = layer.visible;
                let eye_tip = if visible { "Hide layer" } else { "Show layer" };
                if eye_button(ui, visible, eye_tip) {
                    if let Some(doc) = project.active_mut() {
                        if doc.set_layer_visible(id, !visible) {
                            committed = true;
                            ui_state.set_status(
                                StatusKind::Success,
                                if !visible {
                                    format!("Layer '{}' visible", layer.name)
                                } else {
                                    format!("Layer '{}' hidden", layer.name)
                                },
                            );
                        }
                    }
                }
                let locked = layer.locked;
                let padlock_tip = if locked { "Unlock layer" } else { "Lock layer" };
                if lock_button(ui, locked, padlock_tip) {
                    if let Some(doc) = project.active_mut() {
                        if doc.set_layer_locked(id, !locked) {
                            committed = true;
                            ui_state.set_status(
                                StatusKind::Success,
                                if !locked {
                                    format!("Layer '{}' locked", layer.name)
                                } else {
                                    format!("Layer '{}' unlocked", layer.name)
                                },
                            );
                        }
                    }
                }
                // Editable layer name (rename): edit a local buffer, commit on
                // lost focus (Enter included), never more than one snapshot.
                let mut name = ui_state
                    .layer_name_drafts
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| layer.name.clone());
                let name_resp = ui
                    .text_input(&mut name)
                    .w(120.0)
                    .tooltip("Layer name")
                    .response();
                if name_resp.changed {
                    ui_state.layer_name_drafts.insert(id, name.clone());
                }
                if name_resp.lost_focus {
                    if let Some(doc) = project.active_mut() {
                        if doc.rename_layer(id, &name) {
                            ui_state.layer_name_drafts.remove(&id);
                            committed = true;
                            ui_state.set_status(
                                StatusKind::Success,
                                format!("Layer renamed to '{}'", name.trim()),
                            );
                        } else {
                            ui_state.set_status(StatusKind::Error, "Layer name cannot be empty");
                        }
                    }
                }
                // Reorder buttons
                if is_default {
                    ui.text("(default)").text_sm().muted();
                } else {
                    if triangle_button(
                        ui,
                        TriangleDir::Up,
                        true,
                        "Move layer up (towards the front)",
                    ) {
                        if let Some(doc) = project.active_mut() {
                            if doc.move_layer_up(id) {
                                committed = true;
                                ui_state.set_status(
                                    StatusKind::Success,
                                    format!("Layer '{}' moved up", layer.name),
                                );
                            }
                        }
                    }
                    if triangle_button(
                        ui,
                        TriangleDir::Down,
                        true,
                        "Move layer down (towards the back)",
                    ) {
                        if let Some(doc) = project.active_mut() {
                            if doc.move_layer_down(id) {
                                committed = true;
                                ui_state.set_status(
                                    StatusKind::Success,
                                    format!("Layer '{}' moved down", layer.name),
                                );
                            }
                        }
                    }
                }
                if !is_default && ui.button("Delete").clicked() {
                    if let Some(doc) = project.active_mut() {
                        match doc.remove_layer(id) {
                            Ok(()) => {
                                committed = true;
                                ui_state.set_status(StatusKind::Success, "Layer removed");
                            }
                            Err(LayerError::NotEmpty) => {
                                ui_state.set_status(
                                    StatusKind::Warning,
                                    "Layer not empty — move its markups first",
                                );
                            }
                            Err(LayerError::DefaultLayer) => {
                                ui_state
                                    .set_status(StatusKind::Error, "Cannot remove default layer");
                            }
                            Err(LayerError::NotFound) => {}
                        }
                    }
                }
            });
        }
    });

    // Page / scale settings (always reachable, even with a selection).
    ui.collapsible("Scale").default_open(true).children(|ui| {
        let page_idx = if let Some(doc) = project.active() {
            let count = doc.page_count();
            if count == 0 {
                0
            } else {
                ui_state.current_page.min(count - 1)
            }
        } else {
            ui_state.current_page
        };
        let before = project
            .active()
            .and_then(|d| d.pages.get(page_idx).copied())
            .map(|p| p.scale)
            .unwrap_or(Scale::PAPER);
        let mut scale = before;

        // Re-sync custom-ratio inputs when the page changes.
        let page_changed = ui_state.last_scale_page != Some(page_idx);
        if page_changed {
            ui_state.last_scale_page = Some(page_idx);
            ui_state.scale_real_units = before.units_per_point * 72.0;
            ui_state.scale_paper_inches = 1.0;
        }

        ui.text("Presets");
        ui.flow().children(|ui| {
            let presets: [(&str, Scale); 4] = [
                ("1:1", Scale::PAPER),
                (
                    "1 in = 1 ft",
                    Scale::from_ratio(MeasureUnit::Foot, 1.0, 72.0),
                ),
                (
                    "1 in = 10 ft",
                    Scale::from_ratio(MeasureUnit::Foot, 10.0, 72.0),
                ),
                (
                    "1 in = 50 ft",
                    Scale::from_ratio(MeasureUnit::Foot, 50.0, 72.0),
                ),
            ];
            for (label, sc) in presets.iter() {
                if ui.button(*label).clicked() && !same_scale(*sc, before) {
                    scale = *sc;
                    if let Some(doc) = project.active_mut() {
                        if let Some(page) = doc.pages.get_mut(page_idx) {
                            page.scale = scale;
                        }
                        let s = doc.pages.get(page_idx).map(|p| p.scale).unwrap_or(scale);
                        for m in doc.markups.iter_mut().filter(|m| m.page == page_idx) {
                            m.recompute_measurement(s);
                        }
                        doc.touch();
                    }
                    committed = true;
                    ui_state
                        .set_status(StatusKind::Success, format!("Scale → {}", scale.describe()));
                }
            }
        });

        ui.separator();
        ui.text("Unit");
        let unit_options: Vec<_> = MeasureUnit::ALL.iter().map(|u| (*u, u.name())).collect();
        ui.select(&mut scale.unit, &unit_options).w_fill();
        if scale.unit != before.unit {
            let new_unit = scale.unit;
            scale = before.with_display_unit(new_unit);
            if let Some(doc) = project.active_mut() {
                if let Some(page) = doc.pages.get_mut(page_idx) {
                    page.scale = scale;
                }
                let s = doc.pages.get(page_idx).map(|p| p.scale).unwrap_or(scale);
                for m in doc.markups.iter_mut().filter(|m| m.page == page_idx) {
                    m.recompute_measurement(s);
                }
                doc.touch();
            }
            committed = true;
            ui_state.set_status(StatusKind::Success, format!("Unit → {}", scale.unit.name()));
        }

        ui.separator();
        ui.text("Precision (decimal places)");
        let precision_before = project.settings.precision;
        let mut precision = precision_before;
        let precision_resp = ui
            .number_input(&mut precision, 0..=MAX_PRECISION as i32)
            .step(1)
            .response();
        if precision_resp.changed {
            project.settings.set_precision(precision);
        }
        if project.settings.precision != precision_before
            && (precision_resp.released || precision_resp.lost_focus)
        {
            project.touch();
            committed = true;
            ui_state.set_status(
                StatusKind::Success,
                format!("Precision → {}", project.settings.precision),
            );
        }

        ui.separator();
        ui.text("Custom ratio: paper inches = real units");
        ui.row().children(|ui| {
            ui.text("1 in paper =");
            let _ = ui
                .number_input(&mut ui_state.scale_real_units, 0.001..=1_000_000.0)
                .step(0.1)
                .response();
            ui.text(scale.unit.suffix());
            ui.text("over");
            let _ = ui
                .number_input(&mut ui_state.scale_paper_inches, 0.01..=100.0)
                .step(0.1)
                .response();
            ui.text("in paper");
        });
        if ui.button("Apply custom").clicked() {
            if ui_state.scale_real_units <= 0.0 || ui_state.scale_paper_inches <= 0.0 {
                ui_state.set_status(StatusKind::Error, "Scale values must be positive");
            } else {
                let paper_pts = (ui_state.scale_paper_inches * 72.0).max(1.0);
                let new_scale = Scale::from_ratio(scale.unit, ui_state.scale_real_units, paper_pts);
                if !same_scale(new_scale, before) {
                    if let Some(doc) = project.active_mut() {
                        if let Some(page) = doc.pages.get_mut(page_idx) {
                            page.scale = new_scale;
                        }
                        let s = doc
                            .pages
                            .get(page_idx)
                            .map(|p| p.scale)
                            .unwrap_or(new_scale);
                        for m in doc.markups.iter_mut().filter(|m| m.page == page_idx) {
                            m.recompute_measurement(s);
                        }
                        doc.touch();
                    }
                    committed = true;
                    ui_state.set_status(
                        StatusKind::Success,
                        format!("Scale → {}", new_scale.describe()),
                    );
                } else {
                    ui_state.set_status(StatusKind::Info, "Scale unchanged");

                    ui.separator();
                    let page_count = project.active().map(|d| d.page_count()).unwrap_or(0);
                    let apply_enabled = page_count > 1;
                    let was_disabled = ui.disabled;
                    ui.disabled = !apply_enabled;
                    if ui
                        .button("Apply to all pages")
                        .tooltip("Apply this page's scale to every page")
                        .clicked()
                    {
                        let current_scale = project
                            .active()
                            .and_then(|d| d.pages.get(page_idx).copied())
                            .map(|p| p.scale)
                            .unwrap_or(Scale::PAPER);
                        if let Some(doc) = project.active_mut() {
                            let n = doc.apply_scale_to_all_pages(current_scale);
                            committed = true;
                            ui_state.set_status(
                                StatusKind::Success,
                                format!("Scale applied to {} pages", n),
                            );
                        }
                    }
                    ui.disabled = was_disabled;
                }
            }
        }
    });

    let selected: Vec<Uuid> = ui_state.selected.iter().copied().collect();
    let multi = selected.len() > 1;

    if selected.is_empty() {
        ui.text("No selection");
        ui.text("Click a markup on the canvas to edit it.")
            .text_sm()
            .muted();
    } else {
        // Work on a clone of the first selected markup; write it back at the end.
        let first = selected[0];
        let Some(mut m) = project.active().and_then(|d| d.find_markup(first)).cloned() else {
            ui.text("Selected markup no longer exists.")
                .text_sm()
                .muted();
            ui.separator();
            // Render common sections then return.
            ui.collapsible("Project").default_open(true).children(|ui| {
                let mut name = project.name.clone();
                let resp = ui.text_input(&mut name).response();
                if resp.changed {
                    project.rename(name);
                    if resp.lost_focus {
                        committed = true;
                    }
                }
                ui.text("Author");
                let mut author = project.settings.author.clone();
                let resp_a = ui.text_input(&mut author).response();
                if resp_a.changed {
                    project.settings.author = author;
                    ui_state.set_status(StatusKind::Success, "Author updated");
                    if resp_a.lost_focus {
                        committed = true;
                    }
                }
            });
            ui.collapsible("Document")
                .default_open(true)
                .children(|ui| {
                    if let Some(doc) = project.active_mut() {
                        let mut title = doc.title.clone();
                        let resp = ui.text_input(&mut title).response();
                        if resp.changed {
                            doc.title = title;
                            doc.touch();
                            if resp.lost_focus {
                                committed = true;
                            }
                        }
                        ui.text(format!("Pages: {}", doc.page_count()));
                        ui.text(format!("Markups: {}", doc.markups.len()));
                    }
                });
            if ui_state.active_tool.to_kind() == Some(MarkupKind::Stamp) {
                ui.separator();
                ui.text("Stamp preset (tool)");
                let stamp_options: Vec<_> =
                    StampPreset::ALL.iter().map(|p| (*p, p.label())).collect();
                ui.select(&mut ui_state.active_stamp, &stamp_options)
                    .w_fill();
            }
            return committed;
        };

        let editable = project
            .active()
            .map(|d| d.is_markup_editable(&m))
            .unwrap_or(true);

        if multi {
            ui.text(format!("{} selected", selected.len()));

            // Batch status change for multi-select (v0.4-02).
            ui.row().children(|ui| {
                ui.text("Batch Status");
                let status_options: Vec<_> =
                    ReviewStatus::ALL.iter().map(|s| (*s, s.label())).collect();
                let mut batch_status = None::<ReviewStatus>;
                ui.combobox(&mut batch_status, &status_options)
                    .placeholder("Change status…")
                    .w_fill();
                // Note: combobox doesn't directly support the swatch + label pattern like egui's ComboBox.
                // We'd need a custom widget for that. For now, use a simple select.
            });
        }

        let mut edited = false;
        let mut lock_changed = false;

        ui.collapsible("Properties")
            .default_open(true)
            .children(|ui| {
                ui.text(format!("ID: {}", m.id));
                ui.text(format!("Kind: {}", m.kind.label()));
                ui.text(format!("Page: {}", m.page));

                let was_disabled = ui.disabled;
                ui.disabled = !editable || multi;

                if !multi {
                    ui.row().children(|ui| {
                        ui.text("Subject");
                        let mut subj = m.subject.clone();
                        let resp = ui.text_input(&mut subj).response();
                        if resp.changed {
                            m.subject = subj;
                            edited = true;
                            if resp.lost_focus {
                                committed = true;
                            }
                        }
                    });

                    ui.row().children(|ui| {
                        ui.text("Author");
                        let mut auth = m.author.clone();
                        let resp = ui.text_input(&mut auth).response();
                        if resp.changed {
                            m.author = auth;
                            edited = true;
                            if resp.lost_focus {
                                committed = true;
                            }
                        }
                    });

                    // Status with color swatch
                    ui.text("Status");
                    let status_options: Vec<_> =
                        ReviewStatus::ALL.iter().map(|s| (*s, s.label())).collect();
                    ui.select(&mut m.status, &status_options).w_fill();

                    // Condition assignment (R-8): combo for assignable measure markups
                    if editable && m.kind.is_assignable_to_condition() {
                        // Get the current condition assignment
                        let current_cond_id = m.condition_id;
                        let current_cond_name = if let Some(cond_id) = current_cond_id {
                            project
                                .takeoff
                                .conditions
                                .iter()
                                .find(|c| c.id == cond_id)
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| "Unknown".to_string())
                        } else {
                            "Unassigned".to_string()
                        };

                        // Get assignable conditions for this markup kind
                        let measure_kind = m
                            .kind
                            .measure_kind()
                            .expect("assignable kinds have measure_kind");
                        let assignable_conditions: Vec<&TakeoffCondition> = project
                            .takeoff
                            .conditions
                            .iter()
                            .filter(|c| {
                                matches!(
                                    (c.kind, measure_kind),
                                    (ConditionKind::Linear, MeasureKind::Length)
                                        | (ConditionKind::Linear, MeasureKind::Diameter)
                                        | (ConditionKind::Linear, MeasureKind::Radius)
                                        | (ConditionKind::Area, MeasureKind::Area)
                                        | (ConditionKind::Perimeter, MeasureKind::Perimeter)
                                        | (ConditionKind::WallSurface, MeasureKind::Perimeter)
                                        | (ConditionKind::WallSurface, MeasureKind::Length)
                                        | (ConditionKind::Count, MeasureKind::Count)
                                )
                            })
                            .collect();

                        if !assignable_conditions.is_empty() {
                            ui.separator();
                            ui.text("Condition");
                            let mut cond_options: Vec<(Option<Uuid>, String)> =
                                vec![(None, "Unassigned".to_string())];
                            for cond in &assignable_conditions {
                                cond_options.push((
                                    Some(cond.id),
                                    format!("{} ({})", cond.name, cond.kind.label()),
                                ));
                            }
                            let mut selected_cond = current_cond_id;
                            ui.select(&mut selected_cond, &cond_options).w_fill();
                            if selected_cond != current_cond_id {
                                if selected_cond.is_none() {
                                    ui_state.pending_action =
                                        Some(EditorAction::UnassignFromConditions);
                                } else {
                                    ui_state.pending_action = Some(
                                        EditorAction::AssignToCondition(selected_cond.unwrap()),
                                    );
                                }
                            }
                        }
                    }

                    // Stamp preset (spec F-111): only for stamp markups.
                    if editable && m.kind == MarkupKind::Stamp {
                        ui.text("Preset");
                        for preset in StampPreset::ALL.iter() {
                            let is_selected = m.stamp == Some(*preset);
                            let resp = ui.row().children(|ui| {
                                ui.checkbox(&mut false, ""); // placeholder for selection indicator
                                ui.text(preset.label());
                            });
                            // Use a selectable row pattern
                            if ui.button(preset.label()).clicked() && !is_selected {
                                m.stamp = Some(*preset);
                                m.style = m.style.with_stroke(preset.color());
                                edited = true;
                                committed = true;
                                ui_state.set_status(
                                    StatusKind::Success,
                                    format!("Stamp → {}", preset.label()),
                                );
                            }
                        }
                    }

                    // Layer assignment.
                    let default_id = project
                        .active()
                        .map(|d| d.default_layer_id())
                        .unwrap_or_default();
                    let layers: Vec<(Uuid, String)> = project
                        .active()
                        .map(|d| d.layers.iter().map(|l| (l.id, l.name.clone())).collect())
                        .unwrap_or_default();
                    let current_id = m.layer_id.unwrap_or(default_id);
                    let current_name = layers
                        .iter()
                        .find(|(id, _)| *id == current_id)
                        .map(|(_, n)| n.clone())
                        .unwrap_or_else(|| "Layer 1".to_string());
                    let layer_options: Vec<_> = layers
                        .iter()
                        .map(|(id, name)| ((*id, name.clone()), name.clone()))
                        .collect();
                    let mut selected_layer = current_id;
                    ui.select(&mut selected_layer, &layer_options).w_fill();
                    if selected_layer != current_id {
                        m.layer_id = if selected_layer == default_id {
                            None
                        } else {
                            Some(selected_layer)
                        };
                        edited = true;
                        committed = true;
                        let name = layers
                            .iter()
                            .find(|(id, _)| *id == selected_layer)
                            .map(|(_, n)| n.clone())
                            .unwrap_or_default();
                        ui_state.set_status(StatusKind::Success, format!("Layer → {}", name));
                    }
                }

                if !multi {
                    // Layout: numeric position/size entry (single selection).
                    ui.separator();
                    ui.text("Layout");
                    let old_bounds = m.geometry.bounds();
                    let mut x = old_bounds.x;
                    let mut y = old_bounds.y;
                    let mut w = old_bounds.w;
                    let mut h = old_bounds.h;
                    let is_bounds = matches!(m.geometry, MarkupGeometry::Bounds(_));
                    let mut layout_changed = false;
                    let mut interaction_ended = false;
                    ui.row().children(|ui| {
                        ui.text("X");
                        let resp = ui
                            .number_input(&mut x, f32::MIN..=f32::MAX)
                            .step(1.0)
                            .response()
                            .tooltip("X position in page points");
                        if resp.changed {
                            layout_changed = true;
                        }
                        interaction_ended |= resp.released || resp.lost_focus;
                    });
                    ui.row().children(|ui| {
                        ui.text("Y");
                        let resp = ui
                            .number_input(&mut y, f32::MIN..=f32::MAX)
                            .step(1.0)
                            .response()
                            .tooltip("Y position in page points");
                        if resp.changed {
                            layout_changed = true;
                        }
                        interaction_ended |= resp.released || resp.lost_focus;
                    });
                    ui.row().children(|ui| {
                        ui.text("W");
                        let resp = if is_bounds {
                            ui.number_input(&mut w, 1.0..=f32::MAX)
                                .step(1.0)
                                .response()
                                .tooltip("Width in page points")
                        } else {
                            let was_disabled = ui.disabled;
                            ui.disabled = true;
                            let r = ui
                                .number_input(&mut w, 1.0..=f32::MAX)
                                .step(1.0)
                                .response()
                                .tooltip("Resize applies to rectangle shapes");
                            ui.disabled = was_disabled;
                            r
                        };
                        if resp.changed && is_bounds {
                            layout_changed = true;
                        }
                        interaction_ended |= resp.released || resp.lost_focus;
                    });
                    ui.row().children(|ui| {
                        ui.text("H");
                        let resp = if is_bounds {
                            ui.number_input(&mut h, 1.0..=f32::MAX)
                                .step(1.0)
                                .response()
                                .tooltip("Height in page points")
                        } else {
                            let was_disabled = ui.disabled;
                            ui.disabled = true;
                            let r = ui
                                .number_input(&mut h, 1.0..=f32::MAX)
                                .step(1.0)
                                .response()
                                .tooltip("Resize applies to rectangle shapes");
                            ui.disabled = was_disabled;
                            r
                        };
                        if resp.changed && is_bounds {
                            layout_changed = true;
                        }
                        interaction_ended |= resp.released || resp.lost_focus;
                    });
                    if layout_changed {
                        let dx = x - old_bounds.x;
                        let dy = y - old_bounds.y;
                        if dx != 0.0 || dy != 0.0 {
                            m.geometry.translate(dx, dy);
                        }
                        if is_bounds {
                            if let MarkupGeometry::Bounds(r) = &mut m.geometry {
                                r.w = w.max(1.0);
                                r.h = h.max(1.0);
                            }
                        }
                        edited = true;
                    }
                    if layout_changed && interaction_ended {
                        committed = true;
                    }
                }
                // Fill colour.
                ui.text("Fill colour");
                let mut fc = domain_to_cpui(m.style.fill);
                let fill_resp = ui
                    .color_picker(&mut fc)
                    .alpha()
                    .response()
                    .tooltip("Fill colour");
                let fill_colour_changed = fill_resp.changed;
                if fill_colour_changed {
                    m.style.fill = cpui_to_domain(fc);
                    edited = true;
                    committed = true;
                }

                // Fill mode: None / Solid / Highlight.
                ui.text("Fill mode");
                let mut fill_mode = m.style.fill_mode;
                let fill_mode_options = [
                    (FillMode::None, "None"),
                    (FillMode::Solid, "Solid"),
                    (FillMode::Highlight, "Highlight"),
                ];
                ui.select(&mut fill_mode, &fill_mode_options).w_fill();
                if fill_mode != m.style.fill_mode {
                    m.style.fill_mode = fill_mode;
                    edited = true;
                    committed = true;
                }

                // Opacity: slider on the fill alpha channel (0–100%).
                ui.row().children(|ui| {
                    ui.text("Opacity");
                    let mut opacity = (m.style.fill.a as f32 / 255.0 * 100.0).round() as i32;
                    let resp = ui.slider(&mut opacity, 0..=100).response();
                    if resp.changed {
                        m.style.fill = m.style.fill.with_alpha(
                            ((opacity as f32 / 100.0).clamp(0.0, 1.0) * 255.0).round() as u8,
                        );
                        edited = true;
                        if resp.released || resp.lost_focus {
                            committed = true;
                        }
                    }
                    ui.text("%").text_sm().muted();
                });

                // Dash pattern: Solid / Dashed / Dotted.
                ui.text("Dash pattern");
                let mut dash = m.style.dash;
                let dash_options: Vec<_> =
                    DashPattern::ALL.iter().map(|d| (*d, d.label())).collect();
                ui.select(&mut dash, &dash_options).w_fill();
                if dash != m.style.dash {
                    m.style.dash = dash;
                    edited = true;
                    committed = true
                }

                ui.text("Stroke colour");
                let mut sc = domain_to_cpui(m.style.stroke);
                let colour_changed = ui
                    .color_picker(&mut sc)
                    .alpha()
                    .tooltip("Stroke colour")
                    .response()
                    .changed;
                if colour_changed {
                    let c = cpui_to_domain(sc);
                    m.style.stroke = c;
                    // Keep the fill's own translucency (UI audit P1-7):
                    // adopt the new hue but preserve the fill's alpha —
                    // recolouring the stroke used to erase the fill tint.
                    m.style.fill = DomainColor {
                        r: c.r,
                        g: c.g,
                        b: c.b,
                        a: m.style.fill.a,
                    };
                    edited = true;
                    ui_state.colour_pending = Some(c);
                }
                // Commit when the value stops changing (popup closed / no
                // change this frame), exactly one snapshot.
                let pending_commit = ui_state.colour_pending.is_some() && !colour_changed;
                if pending_commit {
                    ui_state.colour_pending = None;
                    committed = true;
                }

                ui.row().children(|ui| {
                    ui.text("Stroke width");
                    let resp = ui.slider(&mut m.style.width, 0.25..=10.0).response();
                    if resp.changed {
                        edited = true;
                        if resp.released || resp.lost_focus {
                            committed = true;
                        }
                    }
                });

                ui.disabled = was_disabled;
            });

        // Lock toggle — always reachable since lock is the edit gate
        // itself: you must be able to unlock a locked markup even when
        // `is_markup_editable` is false.
        ui.row().children(|ui| {
            let label = if m.locked {
                "Unlock markup"
            } else {
                "Lock markup"
            };
            if ui.checkbox(&mut m.locked, label).changed() {
                lock_changed = true;
                edited = true;
                committed = true;
                ui_state.set_status(
                    StatusKind::Success,
                    if m.locked {
                        "Markup locked".to_string()
                    } else {
                        "Markup unlocked".to_string()
                    },
                );
            }
        });

        // Set As Default button
        ui.row().children(|ui| {
            if ui.button("Set As Default").clicked() {
                m.touch();
                edited = true;
                committed = true;
                ui_state.set_status(StatusKind::Success, "Style set as default for markup kind");
                ui_state.default_styles.set_default(m.kind, m.style);
            }
        });

        if !editable {
            ui.text("Locked layer — edits disabled").text_sm().muted();
        }

        if m.kind.is_measure() {
            let scale = project
                .active()
                .and_then(|d| d.pages.get(m.page).copied())
                .map(|p| p.scale)
                .unwrap_or(Scale::PAPER);
            if let Some(meas) = m.measurement {
                ui.separator();
                ui.text("Measurement");
                ui.text(format!(
                    "Value: {}",
                    meas.label_with(scale.unit, project.settings.precision)
                ))
                .text_sm();
                ui.text(format!("Points: {:.2} pt", meas.value_points))
                    .text_sm();
                ui.text(format!(
                    "Scale: {:.6} {}/pt",
                    scale.units_per_point,
                    scale.unit.suffix()
                ))
                .text_sm();
            } else {
                ui.text("Measurement not computed").text_sm().muted();
            }
        }

        ui.collapsible("Comments")
            .default_open(true)
            .children(|ui| {
                if m.comments.is_empty() {
                    ui.text("No comments yet. Select Add Comment…")
                        .text_sm()
                        .muted();
                } else {
                    for c in &m.comments {
                        ui.text(format!("{} · {}", c.author, c.created.format("%H:%M")))
                            .text_sm();
                        ui.text(&c.text).text_sm();
                        ui.separator();
                    }
                }
                let was_disabled = ui.disabled;
                ui.disabled = !editable;
                ui.textarea(comment_text)
                    .multiline(3)
                    .w_fill()
                    .response()
                    .tooltip("Comment text");
                let add_clicked = ui.button("Add Comment").clicked();
                if add_clicked {
                    let author = project.settings.author.clone();
                    if m.add_comment(author, comment_text.clone()).is_some() {
                        comment_text.clear();
                        ui_state.set_status(StatusKind::Success, "Comment added");
                        edited = true;
                        committed = true;
                    }
                }
                ui.disabled = was_disabled;
            });

        // Capture the lock state and id before `m` is moved into the document
        // below: the lock write-back must still work when style edits are
        // disabled.
        let lock_state = m.locked;
        let markup_id = m.id;

        if edited && editable {
            m.touch();
            let scale = project
                .active()
                .and_then(|d| d.pages.get(m.page).copied())
                .map(|p| p.scale)
                .unwrap_or(Scale::PAPER);
            m.recompute_measurement(scale);
            if let Some(doc) = project.active_mut() {
                if multi {
                    doc.apply_style_to(&selected, m.style);
                } else if let Some(slot) = doc.markups.iter().position(|x| x.id == m.id) {
                    doc.markups[slot] = m;
                    doc.touch();
                }
            }
        }

        // Lock write-back — always allowed since lock is the edit gate itself:
        // a locked markup must still be unlockable from the Inspector.
        if lock_changed {
            if let Some(doc) = project.active_mut() {
                if multi {
                    for id in &selected {
                        if let Some(markup) = doc.find_markup_mut(*id) {
                            markup.locked = lock_state;
                            markup.touch();
                        }
                    }
                    doc.touch();
                } else if let Some(slot) = doc.markups.iter().position(|x| x.id == markup_id) {
                    doc.markups[slot].locked = lock_state;
                    doc.markups[slot].touch();
                    doc.touch();
                }
            }
        }
    }

    // Project / Document editors and tool stamp-preset picker: shown when
    // nothing is selected (UI redesign T2: settings are the empty-selection
    // content of the context-sensitive panel).
    if selected.is_empty() {
        ui.collapsible("Project").default_open(true).children(|ui| {
            let mut name = project.name.clone();
            let resp = ui.text_input(&mut name).response();
            if resp.changed {
                project.rename(name);
                if resp.lost_focus {
                    committed = true;
                }
            }
            ui.text("Author");
            let mut author = project.settings.author.clone();
            let resp_a = ui.text_input(&mut author).response();
            if resp_a.changed {
                project.settings.author = author;
                ui_state.set_status(StatusKind::Success, "Author updated");
                if resp_a.lost_focus {
                    committed = true;
                }
            }
        });

        ui.collapsible("Document")
            .default_open(true)
            .children(|ui| {
                if let Some(doc) = project.active_mut() {
                    let mut title = doc.title.clone();
                    let resp = ui.text_input(&mut title).response();
                    if resp.changed {
                        doc.title = title;
                        doc.touch();
                        if resp.lost_focus {
                            committed = true;
                        }
                    }
                    ui.text(format!("Pages: {}", doc.page_count()));
                    ui.text(format!("Markups: {}", doc.markups.len()));
                }
            });

        ui.collapsible("Measurement")
            .default_open(true)
            .children(|ui| {
                ui.text("Default unit (app)");
                let unit_options: Vec<_> =
                    MeasureUnit::ALL.iter().map(|u| (*u, u.name())).collect();
                ui.select(&mut ui_state.unit, &unit_options)
                    .w_fill()
                    .tooltip("App default for new measurements; persisted in preferences.");
            });
        // Bates numbering (spec F-801–F-803): the configuration UI. The stamp
        // is a non-destructive overlay applied at export/print time; this
        // section only edits the persisted configuration and previews the
        // sequence.
        let bates_pages = project.active().map(|d| d.page_count()).unwrap_or(0);
        ui.collapsible("Bates numbering")
            .default_open(true)
            .children(|ui| {
                let bates = &mut project.settings.bates;
                // Undo discipline (UI audit P1-4): discrete controls (checkbox,
                // corner picker) commit immediately; continuous ones (text
                // fields, drag values) apply live so the First/Last previews
                // track, but commit exactly ONE snapshot when the interaction
                // ends. Typing a prefix or dragging Start used to push a
                // snapshot per frame.
                let mut committed_now = ui
                    .checkbox(&mut bates.enabled, "Enable Bates numbering")
                    .changed();
                if committed_now {
                    ui_state.bates_dirty = false;
                }
                let mut interaction_ended = false;
                let was_disabled = ui.disabled;
                ui.disabled = !bates.enabled;
                ui.row().children(|ui| {
                    ui.text("Prefix");
                    let resp = ui.text_input(&mut bates.prefix).response();
                    if resp.changed {
                        ui_state.bates_dirty = true;
                    }
                    interaction_ended |= resp.lost_focus;
                });
                ui.row().children(|ui| {
                    ui.text("Suffix");
                    let resp = ui.text_input(&mut bates.suffix).response();
                    if resp.changed {
                        ui_state.bates_dirty = true;
                    }
                    interaction_ended |= resp.lost_focus;
                });
                ui.row().children(|ui| {
                    ui.text("Start");
                    let mut start = bates.start;
                    let resp = ui
                        .number_input(&mut start, 0..=MAX_BATES_START as i64)
                        .step(1)
                        .response();
                    if resp.changed {
                        bates.start = start;
                        ui_state.bates_dirty = true;
                    }
                    interaction_ended |= resp.released || resp.lost_focus;
                });
                ui.row().children(|ui| {
                    ui.text("Digits");
                    let mut digits = bates.digits;
                    let resp = ui
                        .number_input(&mut digits, MIN_BATES_DIGITS..=MAX_BATES_DIGITS as i32)
                        .step(1)
                        .response();
                    if resp.changed {
                        bates.set_digits(digits);
                        ui_state.bates_dirty = true;
                    }
                    interaction_ended |= resp.released || resp.lost_focus;
                });
                let corner_options: Vec<_> =
                    BatesCorner::ALL.iter().map(|c| (*c, c.label())).collect();
                ui.select(&mut bates.corner, &corner_options).w_fill();
                ui.row().children(|ui| {
                    ui.text("Margin (pt)");
                    let resp = ui
                        .number_input(&mut bates.margin, 0.0..=200.0)
                        .step(1.0)
                        .response();
                    if resp.changed {
                        ui_state.bates_dirty = true;
                    }
                    interaction_ended |= resp.released || resp.lost_focus;
                });
                ui.row().children(|ui| {
                    ui.text("Font size (pt)");
                    let resp = ui
                        .number_input(&mut bates.font_size, 4.0..=72.0)
                        .step(1.0)
                        .response();
                    if resp.changed {
                        ui_state.bates_dirty = true;
                    }
                    interaction_ended |= resp.released || resp.lost_focus;
                });
                ui.row().children(|ui| {
                    ui.text("Pages to stamp");
                    ui.text(format!(
                        "{} of {}",
                        bates.applied_count(bates_pages),
                        bates_pages
                    ))
                    .text_sm()
                    .muted();
                });
                if let Some(first) = bates.stamp_for_page(bates.range.from) {
                    ui.text(format!("First: {first}")).text_sm();
                }
                if let Some(last) = bates.last_stamp(bates_pages) {
                    ui.text(format!("Last: {last}")).text_sm();
                }
                ui.disabled = was_disabled;
                if committed_now || (interaction_ended && ui_state.bates_dirty) {
                    committed = true;
                    ui_state.bates_dirty = false;
                }
            });

        // Takeoff conditions (T8): create new condition
        ui.collapsible("Takeoff").default_open(true).children(|ui| {
            ui.text("Conditions group measurements for quantity schedules.");
            ui.row().h(4.0).children(|_| {}); // spacer
            if ui.button("New condition…").clicked() {
                // Generate a unique default name
                let conditions = &project.takeoff.conditions;
                let mut n = 1;
                let name = loop {
                    let name = format!("Condition {}", n);
                    let normalized = name.to_lowercase();
                    if !conditions
                        .iter()
                        .any(|c| c.name.to_lowercase() == normalized)
                    {
                        break name;
                    }
                    n += 1;
                };

                // Get default colour for Linear kind
                let colour = DomainColor::rgb(0, 128, 255);

                ui_state.takeoff_dialog = Some(crate::ui::app::TakeoffDialogState {
                    editing_id: None,
                    name,
                    kind: ConditionKind::Linear,
                    height: String::new(),
                    height_error: false,
                    colour,
                    notes: String::new(),
                    original_name: String::new(),
                    has_assignments: false,
                    assigned_count: 0,
                    focus_name: true,
                    show_delete_confirm: false,
                });
            }
        });
    }

    // Compact stamp-preset selector for the active Stamp tool (UI state only).
    if ui_state.active_tool.to_kind() == Some(MarkupKind::Stamp) {
        ui.separator();
        ui.text("Stamp preset (tool)");
        let stamp_options: Vec<_> = StampPreset::ALL.iter().map(|p| (*p, p.label())).collect();
        ui.select(&mut ui_state.active_stamp, &stamp_options)
            .w_fill();
    }

    committed
}
