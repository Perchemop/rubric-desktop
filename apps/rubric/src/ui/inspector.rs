//! Inspector: properties, comments, measurement display and settings.

use uuid::Uuid;

use eframe::egui::{self, ComboBox, Ui};

use crate::domain::action::EditorAction;
use crate::domain::{
    markup_geometry::MarkupGeometry,
    markup_stamp::validate_custom_stamp_text,
    style::{palette, Color, DashPattern, FillMode},
    takeoff::{ConditionKind, TakeoffCondition},
    units::{MeasureKind, MeasureUnit, MAX_PRECISION},
    BatesCorner, LayerError, MarkupKind, Project, ReviewStatus, Scale, StampPreset,
    MAX_BATES_DIGITS, MAX_BATES_START, MIN_BATES_DIGITS,
};
use crate::ui::app::{InspectorMode, StatusKind, UiState};
use crate::ui::icon_button::{eye_button, lock_button, triangle_button, TriangleDir};
use rfd;

/// egui temp key for the custom stamp tool draft (v0.8.3 R6). The draft is a
/// per-tool text buffer, not a durable preference, so it lives in egui's
/// session store rather than on [`UiState`].
const CUSTOM_STAMP_TOOL_KEY: &str = "rubric_custom_stamp_tool_draft";

/// egui temp key for the custom stamp inspector draft of a selected markup.
const CUSTOM_STAMP_INSPECTOR_KEY: &str = "rubric_custom_stamp_inspector_draft";

fn custom_stamp_tool_draft(ui: &Ui) -> String {
    ui.ctx()
        .data(|d| d.get_temp::<String>(egui::Id::unique(CUSTOM_STAMP_TOOL_KEY)))
        .unwrap_or_default()
}

fn set_custom_stamp_tool_draft(ui: &Ui, value: String) {
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::unique(CUSTOM_STAMP_TOOL_KEY), value));
}

fn color32_to_domain(c: egui::Color32) -> Color {
    let [r, g, b, a] = c.to_array();
    Color { r, g, b, a }
}

fn domain_to_color32(c: Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Whether two scales describe the same mapping, within float tolerance.
fn same_scale(a: Scale, b: Scale) -> bool {
    a.unit == b.unit && (a.units_per_point - b.units_per_point).abs() < 1e-9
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

    let output = egui::ScrollArea::vertical()
        .id_salt("rubric_inspector_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.heading("Inspector");
            ui.separator();

            // Status legend (spec F-305): one row per status with swatch + label + count.
            ui.collapsing("Status legend", |ui| {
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
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        ui.painter().circle_filled(
                            rect.center(),
                            5.0,
                            domain_to_color32(s.color()),
                        );
                        ui.label(s.label());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.small(counts[i].to_string());
                        });
                    });
                }
            });

            if project.active().is_none() {
                ui.small("No active document.");
                return false;
            }

            // Layers panel (compact section). Always available.
            ui.collapsing("Layers", |ui| {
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
                    ui.horizontal(|ui| {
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
                            .add(egui::TextEdit::singleline(&mut name).desired_width(120.0))
                            .on_hover_text("Layer name");
                        if name_resp.changed() {
                            ui_state.layer_name_drafts.insert(id, name.clone());
                        }
                        if name_resp.lost_focus() {
                            if let Some(doc) = project.active_mut() {
                                if doc.rename_layer(id, &name) {
                                    ui_state.layer_name_drafts.remove(&id);
                                    committed = true;
                                    ui_state.set_status(
                                        StatusKind::Success,
                                        format!("Layer renamed to '{}'", name.trim()),
                                    );
                                } else {
                                    ui_state.set_status(
                                        StatusKind::Error,
                                        "Layer name cannot be empty",
                                    );
                                }
                            }
                        }
                        // Reorder buttons
                        if is_default {
                            ui.small("(default)");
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
                                        ui_state.set_status(
                                            StatusKind::Error,
                                            "Cannot remove default layer",
                                        );
                                    }
                                    Err(LayerError::NotFound) => {}
                                }
                            }
                        }
                    });
                }
            });

            // Page / scale settings (always reachable, even with a selection).
            ui.collapsing("Scale", |ui| {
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

                ui.label("Presets");
                ui.horizontal_wrapped(|ui| {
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
                            ui_state.set_status(
                                StatusKind::Success,
                                format!("Scale → {}", scale.describe()),
                            );
                        }
                    }
                });

                ui.separator();
                ui.label("Unit");
                let mut unit_changed = false;
                ComboBox::from_label("Display unit")
                    .selected_text(scale.unit.name())
                    .show_ui(ui, |ui| {
                        for u in MeasureUnit::ALL.iter() {
                            if ui.selectable_value(&mut scale.unit, *u, u.name()).clicked() {
                                unit_changed = true;
                            }
                        }
                    });
                if unit_changed && scale.unit != before.unit {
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
                    ui_state
                        .set_status(StatusKind::Success, format!("Unit → {}", scale.unit.name()));
                }

                ui.separator();
                ui.label("Precision (decimal places)");
                let precision_before = project.settings.precision;
                let mut precision = precision_before;
                let precision_resp = ui.add(
                    egui::DragValue::new(&mut precision)
                        .speed(1.0)
                        .range(0..=MAX_PRECISION),
                );
                if precision_resp.changed() {
                    project.settings.set_precision(precision);
                }
                if project.settings.precision != precision_before
                    && (precision_resp.drag_stopped() || precision_resp.lost_focus())
                {
                    project.touch();
                    committed = true;
                    ui_state.set_status(
                        StatusKind::Success,
                        format!("Precision → {}", project.settings.precision),
                    );
                }

                ui.separator();
                ui.label("Custom ratio: paper inches = real units");
                ui.horizontal(|ui| {
                    ui.label("1 in paper =");
                    let _ = ui.add(
                        egui::DragValue::new(&mut ui_state.scale_real_units)
                            .speed(0.1)
                            .range(0.001..=1_000_000.0),
                    );
                    ui.label(scale.unit.suffix());
                    ui.label("over");
                    let _ = ui.add(
                        egui::DragValue::new(&mut ui_state.scale_paper_inches)
                            .speed(0.1)
                            .range(0.01..=100.0),
                    );
                    ui.label("in paper");
                });
                if ui.button("Apply custom").clicked() {
                    if ui_state.scale_real_units <= 0.0 || ui_state.scale_paper_inches <= 0.0 {
                        ui_state.set_status(StatusKind::Error, "Scale values must be positive");
                    } else {
                        let paper_pts = (ui_state.scale_paper_inches * 72.0).max(1.0);
                        let new_scale =
                            Scale::from_ratio(scale.unit, ui_state.scale_real_units, paper_pts);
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
                            if ui
                                .add_enabled(apply_enabled, egui::Button::new("Apply to all pages"))
                                .on_hover_text("Apply this page's scale to every page")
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
                        }
                    }
                }
            });

            let selected: Vec<Uuid> = ui_state.selected.iter().copied().collect();
            let multi = selected.len() > 1;

            if selected.is_empty() {
                ui.label("No selection");
                ui.small("Click a markup on the canvas to edit it.");
            } else {
                // Work on a clone of the first selected markup; write it back at the end.
                let first = selected[0];
                let Some(mut m) = project.active().and_then(|d| d.find_markup(first)).cloned()
                else {
                    ui.small("Selected markup no longer exists.");
                    // Skip property editing; Project/Document sections render below.
                    // Jump to them by leaving this block.
                    // (Nothing else to do here.)
                    // We still need to avoid running the property code, so return early
                    // but the common sections below would be skipped. To keep them
                    // reachable, duplicate minimal: actually fall through by not returning.
                    // Rust requires the binding, so handle via a flag instead.
                    ui.separator();
                    // Render common sections then return.
                    ui.collapsing("Project", |ui| {
                        let mut name = project.name.clone();
                        let resp = ui.text_edit_singleline(&mut name);
                        if resp.changed() {
                            project.rename(name);
                            if resp.lost_focus() {
                                committed = true;
                            }
                        }
                        ui.label("Author");
                        let mut author = project.settings.author.clone();
                        let resp_a = ui.text_edit_singleline(&mut author);
                        if resp_a.changed() {
                            project.settings.author = author;
                            ui_state.set_status(StatusKind::Success, "Author updated");
                            if resp_a.lost_focus() {
                                committed = true;
                            }
                        }
                    });
                    ui.collapsing("Document", |ui| {
                        if let Some(doc) = project.active_mut() {
                            let mut title = doc.title.clone();
                            let resp = ui.text_edit_singleline(&mut title);
                            if resp.changed() {
                                doc.title = title;
                                doc.touch();
                                if resp.lost_focus() {
                                    committed = true;
                                }
                            }
                            ui.label(format!("Pages: {}", doc.page_count()));
                            ui.label(format!("Markups: {}", doc.markups.len()));
                        }
                    });
                    if ui_state.active_tool.to_kind() == Some(MarkupKind::Stamp) {
                        ui.separator();
                        ui.label("Stamp preset (tool)");
                        ComboBox::from_label("Preset")
                            .selected_text(ui_state.active_stamp.label())
                            .show_ui(ui, |ui| {
                                for preset in StampPreset::ALL.iter() {
                                    if ui
                                        .selectable_value(
                                            &mut ui_state.active_stamp,
                                            *preset,
                                            preset.label(),
                                        )
                                        .clicked()
                                    {
                                        ui_state.set_status(
                                            StatusKind::Success,
                                            format!("Stamp tool → {}", preset.label()),
                                        );
                                    }
                                }
                            });
                        // Custom stamp text (v0.8.3 R6): a validated free-text stamp
                        // applied at creation. Invalid text is rejected inline.
                        ui.label("Custom text");
                        let mut draft = custom_stamp_tool_draft(ui);
                        let response = egui::TextEdit::singleline(&mut draft)
                            .hint_text("e.g. HOLD, NCR-2")
                            .desired_width(140.0)
                            .show(ui);
                        set_custom_stamp_tool_draft(ui, draft.clone());
                        let enter = response.response.has_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if response.response.lost_focus() || enter {
                            match validate_custom_stamp_text(&draft) {
                                Ok(text) => {
                                    set_custom_stamp_tool_draft(ui, text);
                                    ui_state.set_status(
                                        StatusKind::Success,
                                        "Custom stamp text set for the Stamp tool",
                                    );
                                }
                                Err(reason) => {
                                    ui_state.set_status(
                                        StatusKind::Error,
                                        format!("Custom stamp rejected: {reason}"),
                                    );
                                }
                            }
                        }
                    }
                    return committed;
                };

                let editable = project
                    .active()
                    .map(|d| d.is_markup_editable(&m))
                    .unwrap_or(true);

                if multi {
                    ui.label(format!("{} selected", selected.len()));

                    // Batch status change for multi-select (v0.4-02).
                    ui.horizontal(|ui| {
                        ui.label("Batch Status");
                        ComboBox::from_id_salt("batch_status")
                            .selected_text("Change status…")
                            .show_ui(ui, |ui| {
                                for s in ReviewStatus::ALL.iter() {
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(12.0, 12.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(
                                            rect.center(),
                                            5.0,
                                            domain_to_color32(s.color()),
                                        );
                                        if ui.selectable_label(false, s.label()).clicked() {
                                            // v0.8.8 R6: defer to the app layer so the
                                            // history snapshot precedes the mutation and
                                            // one undo covers the whole batch.
                                            ui_state.pending_status_apply =
                                                Some((selected.clone(), *s));
                                        }
                                    });
                                }
                            });
                    });
                }

                let mut edited = false;
                let mut lock_changed = false;

                egui::CollapsingHeader::new("Properties")
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label(format!("ID: {}", m.id));
                        ui.label(format!("Kind: {}", m.kind.label()));
                        ui.label(format!("Page: {}", m.page));

                        ui.add_enabled_ui(editable, |ui| {
                            if !multi {
                                ui.horizontal(|ui| {
                                    ui.label("Subject");
                                    let mut subj = m.subject.clone();
                                    let resp = ui.text_edit_singleline(&mut subj);
                                    if resp.changed() {
                                        m.subject = subj;
                                        edited = true;
                                        if resp.lost_focus() {
                                            committed = true;
                                        }
                                    }
                                });

                                ui.horizontal(|ui| {
                                    ui.label("Author");
                                    let mut auth = m.author.clone();
                                    let resp = ui.text_edit_singleline(&mut auth);
                                    if resp.changed() {
                                        m.author = auth;
                                        edited = true;
                                        if resp.lost_focus() {
                                            committed = true;
                                        }
                                    }
                                });

                                ComboBox::from_label("Status")
                                    .selected_text(
                                        egui::RichText::new(m.status.label())
                                            .color(domain_to_color32(m.status.color())),
                                    )
                                    .show_ui(ui, |ui| {
                                        for s in ReviewStatus::ALL.iter() {
                                            ui.horizontal(|ui| {
                                                let (rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(12.0, 12.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    rect.center(),
                                                    5.0,
                                                    domain_to_color32(s.color()),
                                                );
                                                if ui
                                                    .selectable_label(m.status == *s, s.label())
                                                    .clicked()
                                                    && m.status != *s
                                                {
                                                    m.status = *s;
                                                    ui_state.set_status(
                                                        StatusKind::Success,
                                                        format!("Status → {}", s.label()),
                                                    );
                                                    edited = true;
                                                    committed = true;
                                                }
                                            });
                                        }
                                    });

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
                                                    | (
                                                        ConditionKind::Linear,
                                                        MeasureKind::Diameter
                                                    )
                                                    | (ConditionKind::Linear, MeasureKind::Radius)
                                                    | (ConditionKind::Area, MeasureKind::Area)
                                                    | (
                                                        ConditionKind::Perimeter,
                                                        MeasureKind::Perimeter
                                                    )
                                                    | (
                                                        ConditionKind::WallSurface,
                                                        MeasureKind::Perimeter
                                                    )
                                                    | (
                                                        ConditionKind::WallSurface,
                                                        MeasureKind::Length
                                                    )
                                                    | (ConditionKind::Count, MeasureKind::Count)
                                            )
                                        })
                                        .collect();

                                    if !assignable_conditions.is_empty() {
                                        ui.separator();
                                        ui.label("Condition");
                                        ComboBox::from_label("Condition")
                                            .selected_text(current_cond_name)
                                            .show_ui(ui, |ui| {
                                                // Unassign option
                                                if ui
                                                    .selectable_label(
                                                        current_cond_id.is_none(),
                                                        "Unassigned",
                                                    )
                                                    .clicked()
                                                    && current_cond_id.is_some()
                                                {
                                                    ui_state.pending_action =
                                                        Some(EditorAction::UnassignFromConditions);
                                                    ui.close();
                                                }
                                                // Assignable conditions
                                                for cond in &assignable_conditions {
                                                    let label = format!(
                                                        "{} ({})",
                                                        cond.name,
                                                        cond.kind.label()
                                                    );
                                                    if ui
                                                        .selectable_label(
                                                            current_cond_id == Some(cond.id),
                                                            label,
                                                        )
                                                        .clicked()
                                                        && current_cond_id != Some(cond.id)
                                                    {
                                                        ui_state.pending_action =
                                                            Some(EditorAction::AssignToCondition(
                                                                cond.id,
                                                            ));
                                                        ui.close();
                                                    }
                                                }
                                            });
                                    }
                                }

                                // Stamp preset (spec F-111): only for stamp markups.
                                if editable && m.kind == MarkupKind::Stamp {
                                    ui.label("Preset");
                                    for preset in StampPreset::ALL.iter() {
                                        let clicked = ui
                                            .selectable_label(
                                                m.stamp == Some(*preset),
                                                preset.label(),
                                            )
                                            .clicked();
                                        if clicked && m.stamp != Some(*preset) {
                                            m.stamp = Some(*preset);
                                            m.custom_stamp = None;
                                            m.image_stamp_path = None;
                                            m.style = m.style.with_stroke(preset.color());
                                            edited = true;
                                            committed = true;
                                            ui_state.set_status(
                                                StatusKind::Success,
                                                format!("Stamp -> {}", preset.label()),
                                            );
                                        }
                                    }
                                    // Image file picker for StampPreset::Image (v0.8.6 P1)
                                    if m.stamp == Some(StampPreset::Image) {
                                        ui.label("Image file");
                                        let mut path_buf =
                                            m.image_stamp_path.clone().unwrap_or_default();
                                        let response = egui::TextEdit::singleline(&mut path_buf)
                                            .hint_text("Path to PNG/SVG image")
                                            .desired_width(140.0)
                                            .show(ui);
                                        if response.response.lost_focus()
                                            || response.response.changed()
                                        {
                                            if !path_buf.is_empty() {
                                                m.image_stamp_path = Some(path_buf);
                                                edited = true;
                                                committed = true;
                                                ui_state.set_status(
                                                    StatusKind::Success,
                                                    "Image stamp path set",
                                                );
                                            } else {
                                                m.image_stamp_path = None;
                                            }
                                        }
                                        if ui.button("Load...").clicked() {
                                            if let Some(path) = rfd::FileDialog::new()
                                                .add_filter("Images", &["png", "svg"])
                                                .pick_file()
                                            {
                                                m.image_stamp_path =
                                                    Some(path.display().to_string());
                                                edited = true;
                                                committed = true;
                                                ui_state.set_status(
                                                    StatusKind::Success,
                                                    "Image loaded",
                                                );
                                            }
                                        }
                                    }
                                    // Custom stamp text (v0.8.3 R6): validated free text
                                    // replacing the preset's drawn content (spec R7/R8).
                                    // Invalid text is rejected inline; no panic.
                                    if m.stamp != Some(StampPreset::Image) {
                                        ui.label("Custom text");
                                        let mut draft = ui
                                            .ctx()
                                            .data(|d| {
                                                d.get_temp::<String>(egui::Id::unique(
                                                    CUSTOM_STAMP_INSPECTOR_KEY,
                                                ))
                                            })
                                            .unwrap_or_else(|| {
                                                m.custom_stamp.clone().unwrap_or_default()
                                            });
                                        let response = egui::TextEdit::singleline(&mut draft)
                                            .hint_text("e.g. HOLD, NCR-2")
                                            .desired_width(140.0)
                                            .show(ui);
                                        ui.ctx().data_mut(|d| {
                                            d.insert_temp(
                                                egui::Id::unique(CUSTOM_STAMP_INSPECTOR_KEY),
                                                draft.clone(),
                                            )
                                        });
                                        let enter = response.response.has_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if response.response.lost_focus() || enter {
                                            match validate_custom_stamp_text(&draft) {
                                                Ok(text) => {
                                                    m.custom_stamp = Some(text);
                                                    m.style = m.style.with_stroke(palette::AMBER);
                                                    edited = true;
                                                    committed = true;
                                                    ui_state.set_status(
                                                        StatusKind::Success,
                                                        "Custom stamp applied",
                                                    );
                                                }
                                                Err(reason) => {
                                                    ui_state.set_status(
                                                        StatusKind::Error,
                                                        format!("Custom stamp rejected: {reason}"),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    if m.custom_stamp.is_some() {
                                        ui.small("Custom text replaces the preset's word or glyph");
                                    }
                                }

                                // Layer assignment.
                                let default_id = project
                                    .active()
                                    .map(|d| d.default_layer_id())
                                    .unwrap_or_default();
                                let layers: Vec<(Uuid, String)> = project
                                    .active()
                                    .map(|d| {
                                        d.layers.iter().map(|l| (l.id, l.name.clone())).collect()
                                    })
                                    .unwrap_or_default();
                                let current_id = m.layer_id.unwrap_or(default_id);
                                let current_name = layers
                                    .iter()
                                    .find(|(id, _)| *id == current_id)
                                    .map(|(_, n)| n.clone())
                                    .unwrap_or_else(|| "Layer 1".to_string());
                                ComboBox::from_label("Layer")
                                    .selected_text(current_name)
                                    .show_ui(ui, |ui| {
                                        for (id, name) in &layers {
                                            if ui
                                                .selectable_label(current_id == *id, name)
                                                .clicked()
                                            {
                                                m.layer_id = if *id == default_id {
                                                    None
                                                } else {
                                                    Some(*id)
                                                };
                                                edited = true;
                                                committed = true;
                                                ui_state.set_status(
                                                    StatusKind::Success,
                                                    format!("Layer → {}", name),
                                                );
                                            }
                                        }
                                    });
                            }

                            if !multi {
                                // Layout: numeric position/size entry (single selection).
                                ui.separator();
                                ui.label("Layout");
                                let old_bounds = m.geometry.bounds();
                                let mut x = old_bounds.x;
                                let mut y = old_bounds.y;
                                let mut w = old_bounds.w;
                                let mut h = old_bounds.h;
                                let is_bounds = matches!(m.geometry, MarkupGeometry::Bounds(_));
                                let mut layout_changed = false;
                                let mut interaction_ended = false;
                                ui.horizontal(|ui| {
                                    ui.label("X");
                                    let resp = ui
                                        .add(egui::DragValue::new(&mut x).speed(1.0))
                                        .on_hover_text("X position in page points");
                                    if resp.changed() {
                                        layout_changed = true;
                                    }
                                    interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Y");
                                    let resp = ui
                                        .add(egui::DragValue::new(&mut y).speed(1.0))
                                        .on_hover_text("Y position in page points");
                                    if resp.changed() {
                                        layout_changed = true;
                                    }
                                    interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                                });
                                ui.horizontal(|ui| {
                                    ui.label("W");
                                    let resp = if is_bounds {
                                        ui.add(
                                            egui::DragValue::new(&mut w)
                                                .speed(1.0)
                                                .range(1.0..=f32::MAX),
                                        )
                                        .on_hover_text("Width in page points")
                                    } else {
                                        ui.add_enabled(
                                            false,
                                            egui::DragValue::new(&mut w).speed(1.0),
                                        )
                                        .on_hover_text("Resize applies to rectangle shapes")
                                    };
                                    if resp.changed() && is_bounds {
                                        layout_changed = true;
                                    }
                                    interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                                });
                                ui.horizontal(|ui| {
                                    ui.label("H");
                                    let resp = if is_bounds {
                                        ui.add(
                                            egui::DragValue::new(&mut h)
                                                .speed(1.0)
                                                .range(1.0..=f32::MAX),
                                        )
                                        .on_hover_text("Height in page points")
                                    } else {
                                        ui.add_enabled(
                                            false,
                                            egui::DragValue::new(&mut h).speed(1.0),
                                        )
                                        .on_hover_text("Resize applies to rectangle shapes")
                                    };
                                    if resp.changed() && is_bounds {
                                        layout_changed = true;
                                    }
                                    interaction_ended |= resp.drag_stopped() || resp.lost_focus();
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
                            ui.label("Fill colour");
                            let mut fc = domain_to_color32(m.style.fill);
                            let fill_resp = ui
                                .color_edit_button_srgba(&mut fc)
                                .on_hover_text("Fill colour");
                            let fill_colour_changed = fill_resp.changed();
                            if fill_colour_changed {
                                m.style.fill = color32_to_domain(fc);
                                edited = true;
                                committed = true;
                            }

                            // Fill mode: None / Solid / Highlight.
                            ui.label("Fill mode");
                            let mut fill_mode = m.style.fill_mode;
                            let mut fill_mode_changed = false;
                            egui::ComboBox::from_id_salt("fill_mode")
                                .selected_text(match fill_mode {
                                    FillMode::None => "None",
                                    FillMode::Solid => "Solid",
                                    FillMode::Highlight => "Highlight",
                                })
                                .show_ui(ui, |ui| {
                                    for (mode, label) in [
                                        (FillMode::None, "None"),
                                        (FillMode::Solid, "Solid"),
                                        (FillMode::Highlight, "Highlight"),
                                    ] {
                                        if ui
                                            .selectable_value(&mut fill_mode, mode, label)
                                            .clicked()
                                        {
                                            fill_mode_changed = true;
                                        }
                                    }
                                });
                            if fill_mode_changed {
                                m.style.fill_mode = fill_mode;
                                edited = true;
                                committed = true;
                            }

                            // Opacity: slider on the fill alpha channel (0–100%).
                            ui.horizontal(|ui| {
                                ui.label("Opacity");
                                let mut opacity =
                                    (m.style.fill.a as f32 / 255.0 * 100.0).round() as i32;
                                let resp = ui.add(
                                    egui::Slider::new(&mut opacity, 0..=100)
                                        .suffix("%")
                                        .text("Opacity"),
                                );
                                if resp.changed() {
                                    m.style.fill = m
                                        .style
                                        .fill
                                        .with_alpha((opacity as f32 / 100.0 * 255.0).round() as u8);
                                    edited = true;
                                    if resp.drag_stopped() || resp.lost_focus() {
                                        committed = true;
                                    }
                                }
                            });

                            // Dash pattern: Solid / Dashed / Dotted.
                            ui.label("Dash pattern");
                            let mut dash = m.style.dash;
                            let mut dash_changed = false;
                            egui::ComboBox::from_id_salt("dash_pattern")
                                .selected_text(dash.label())
                                .show_ui(ui, |ui| {
                                    for mode in DashPattern::ALL.iter() {
                                        if ui
                                            .selectable_value(&mut dash, *mode, mode.label())
                                            .clicked()
                                        {
                                            dash_changed = true;
                                        }
                                    }
                                });
                            if dash_changed {
                                m.style.dash = dash;
                                edited = true;
                                committed = true;
                            }

                            ui.label("Stroke colour");
                            let mut sc = domain_to_color32(m.style.stroke);
                            let colour_changed = ui
                                .color_edit_button_srgba(&mut sc)
                                .on_hover_text("Stroke colour")
                                .changed();
                            if colour_changed {
                                let c = color32_to_domain(sc);
                                m.style.stroke = c;
                                // Keep the fill's own translucency (UI audit P1-7):
                                // adopt the new hue but preserve the fill's alpha —
                                // recolouring the stroke used to erase the fill tint.
                                m.style.fill = Color {
                                    r: c.r,
                                    g: c.g,
                                    b: c.b,
                                    a: m.style.fill.a,
                                };
                                edited = true;
                                ui_state.colour_pending = Some(sc);
                            }
                            // Commit when the value stops changing (popup closed / no
                            // change this frame), exactly one snapshot.
                            let pending_commit =
                                ui_state.colour_pending.is_some() && !colour_changed;
                            if pending_commit {
                                ui_state.colour_pending = None;
                                committed = true;
                            }

                            ui.horizontal(|ui| {
                                ui.label("Stroke width");
                                let resp = ui.add(
                                    egui::Slider::new(&mut m.style.width, 0.25..=10.0)
                                        .text("Stroke width"),
                                );
                                if resp.changed() {
                                    edited = true;
                                    if resp.drag_stopped() || resp.lost_focus() {
                                        committed = true;
                                    }
                                };
                            });

                            // Lock toggle — always reachable since lock is the edit gate
                            // itself: you must be able to unlock a locked markup even when
                            // `is_markup_editable` is false.
                            ui.horizontal(|ui| {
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
                            ui.horizontal(|ui| {
                                if ui.button("Set As Default").clicked() {
                                    m.touch();
                                    edited = true;
                                    committed = true;
                                    ui_state.set_status(
                                        StatusKind::Success,
                                        "Style set as default for markup kind",
                                    );
                                    ui_state.default_styles.set_default(m.kind, m.style);
                                }
                            });

                            if !editable {
                                ui.small("Locked layer — edits disabled");
                            }

                            if m.kind.is_measure() {
                                let scale = project
                                    .active()
                                    .and_then(|d| d.pages.get(m.page).copied())
                                    .map(|p| p.scale)
                                    .unwrap_or(Scale::PAPER);
                                if let Some(meas) = m.measurement {
                                    ui.separator();
                                    ui.label("Measurement");
                                    ui.small(format!(
                                        "Value: {}",
                                        meas.label_with(scale.unit, project.settings.precision)
                                    ));
                                    ui.small(format!("Points: {:.2} pt", meas.value_points));
                                    ui.small(format!(
                                        "Scale: {:.6} {}/pt",
                                        scale.units_per_point,
                                        scale.unit.suffix()
                                    ));
                                } else {
                                    ui.small("Measurement not computed");
                                }
                            }
                        });
                    });

                ui.collapsing("Comments", |ui| {
                    if m.comments.is_empty() {
                        ui.small("No comments yet. Select Add Comment…");
                    } else {
                        for c in &m.comments {
                            ui.label(format!("{} · {}", c.author, c.created.format("%H:%M")));
                            ui.small(&c.text);
                            ui.separator();
                        }
                    }
                    ui.add_enabled_ui(editable, |ui| {
                        ui.text_edit_multiline(comment_text)
                            .on_hover_text("Comment text");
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
                    });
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
                        } else if let Some(slot) =
                            doc.markups.iter().position(|x| x.id == markup_id)
                        {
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
                ui.collapsing("Project", |ui| {
                    let mut name = project.name.clone();
                    let resp = ui.text_edit_singleline(&mut name);
                    if resp.changed() {
                        project.rename(name);
                        if resp.lost_focus() {
                            committed = true;
                        }
                    }
                    ui.label("Author");
                    let mut author = project.settings.author.clone();
                    let resp_a = ui.text_edit_singleline(&mut author);
                    if resp_a.changed() {
                        project.settings.author = author;
                        ui_state.set_status(StatusKind::Success, "Author updated");
                        if resp_a.lost_focus() {
                            committed = true;
                        }
                    }
                });

                ui.collapsing("Document", |ui| {
                    if let Some(doc) = project.active_mut() {
                        let mut title = doc.title.clone();
                        let resp = ui.text_edit_singleline(&mut title);
                        if resp.changed() {
                            doc.title = title;
                            doc.touch();
                            if resp.lost_focus() {
                                committed = true;
                            }
                        }
                        ui.label(format!("Pages: {}", doc.page_count()));
                        ui.label(format!("Markups: {}", doc.markups.len()));
                    }
                });

                ui.collapsing("Measurement", |ui| {
                    ui.label("Default unit (app)");
                    let _ = ComboBox::from_id_salt("default_measure_unit")
                        .selected_text(ui_state.unit.name())
                        .show_ui(ui, |ui| {
                            for u in MeasureUnit::ALL.iter() {
                                ui.selectable_value(&mut ui_state.unit, *u, u.name());
                            }
                        })
                        .response
                        .on_hover_text(
                            "App default for new measurements; persisted in preferences.",
                        );
                });
                // Bates numbering (spec F-801–F-803): the configuration UI. The stamp
                // is a non-destructive overlay applied at export/print time; this
                // section only edits the persisted configuration and previews the
                // sequence.
                let bates_pages = project.active().map(|d| d.page_count()).unwrap_or(0);
                ui.collapsing("Bates numbering", |ui| {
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
                    ui.add_enabled_ui(bates.enabled, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Prefix");
                            let resp = ui.text_edit_singleline(&mut bates.prefix);
                            if resp.changed() {
                                ui_state.bates_dirty = true;
                            }
                            interaction_ended |= resp.lost_focus();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Suffix");
                            let resp = ui.text_edit_singleline(&mut bates.suffix);
                            if resp.changed() {
                                ui_state.bates_dirty = true;
                            }
                            interaction_ended |= resp.lost_focus();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Start");
                            let mut start = bates.start;
                            let resp =
                                ui.add(egui::DragValue::new(&mut start).range(0..=MAX_BATES_START));
                            if resp.changed() {
                                bates.start = start;
                                ui_state.bates_dirty = true;
                            }
                            interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Digits");
                            let mut digits = bates.digits;
                            let resp = ui.add(
                                egui::DragValue::new(&mut digits)
                                    .range(MIN_BATES_DIGITS..=MAX_BATES_DIGITS),
                            );
                            if resp.changed() {
                                bates.set_digits(digits);
                                ui_state.bates_dirty = true;
                            }
                            interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                        });
                        ComboBox::from_id_salt("bates_corner")
                            .selected_text(bates.corner.label())
                            .show_ui(ui, |ui| {
                                for corner in BatesCorner::ALL {
                                    if ui
                                        .selectable_value(&mut bates.corner, corner, corner.label())
                                        .changed()
                                    {
                                        committed_now = true;
                                        ui_state.bates_dirty = false;
                                    }
                                }
                            });
                        ui.horizontal(|ui| {
                            ui.label("Margin (pt)");
                            let resp =
                                ui.add(egui::DragValue::new(&mut bates.margin).range(0.0..=200.0));
                            if resp.changed() {
                                ui_state.bates_dirty = true;
                            }
                            interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Font size (pt)");
                            let resp = ui
                                .add(egui::DragValue::new(&mut bates.font_size).range(4.0..=72.0));
                            if resp.changed() {
                                ui_state.bates_dirty = true;
                            }
                            interaction_ended |= resp.drag_stopped() || resp.lost_focus();
                        });
                        ui.horizontal(|ui| {
                            ui.label("Pages to stamp");
                            ui.small(format!(
                                "{} of {}",
                                bates.applied_count(bates_pages),
                                bates_pages
                            ));
                        });
                        if let Some(first) = bates.stamp_for_page(bates.range.from) {
                            ui.small(format!("First: {first}"));
                        }
                        if let Some(last) = bates.last_stamp(bates_pages) {
                            ui.small(format!("Last: {last}"));
                        }
                    });
                    if committed_now || (interaction_ended && ui_state.bates_dirty) {
                        committed = true;
                        ui_state.bates_dirty = false;
                    }
                });

                // Takeoff conditions (T8): create new condition
                ui.collapsing("Takeoff", |ui| {
                    ui.label("Conditions group measurements for quantity schedules.");
                    ui.add_space(4.0);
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
                        let colour = Color::rgb(0, 128, 255);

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
                ui.label("Stamp preset (tool)");
                ComboBox::from_label("Preset")
                    .selected_text(ui_state.active_stamp.label())
                    .show_ui(ui, |ui| {
                        for preset in StampPreset::ALL.iter() {
                            if ui
                                .selectable_value(
                                    &mut ui_state.active_stamp,
                                    *preset,
                                    preset.label(),
                                )
                                .clicked()
                            {
                                ui_state.set_status(
                                    StatusKind::Success,
                                    format!("Stamp tool → {}", preset.label()),
                                );
                            }
                        }
                    });
                // Custom stamp text (v0.8.3 R6): validated free text applied to new
                // stamps placed with the tool. Invalid text is rejected inline.
                ui.label("Custom text");
                let mut draft = custom_stamp_tool_draft(ui);
                let response = egui::TextEdit::singleline(&mut draft)
                    .hint_text("e.g. HOLD, NCR-2")
                    .desired_width(140.0)
                    .show(ui);
                set_custom_stamp_tool_draft(ui, draft.clone());
                let enter =
                    response.response.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if response.response.lost_focus() || enter {
                    match validate_custom_stamp_text(&draft) {
                        Ok(text) => {
                            set_custom_stamp_tool_draft(ui, text);
                            ui_state.set_status(
                                StatusKind::Success,
                                "Custom stamp text set for the tool",
                            );
                        }
                        Err(reason) => {
                            ui_state.set_status(
                                StatusKind::Error,
                                format!("Custom stamp rejected: {reason}"),
                            );
                        }
                    }
                }
            }
            committed
        });
    output.inner
}
