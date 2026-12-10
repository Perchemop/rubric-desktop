//! Shared editor context menu (spec F-603).
//!
//! Both the canvas and the inspector attach the *same* menu: the canvas to its
//! page response and the inspector to its panel response. Building it once
//! keeps the two in lockstep.
//!
//! The menu never executes a command itself. It records the choice on
//! [`UiState`] (`pending_action`, or `active_tool` for the tool submenu) so a
//! single path in `RubricApp` performs the work and owns history snapshots and
//! status text.

use eframe::egui::{self, Ui};

use crate::domain::project;
use crate::domain::{
    session::StatusKind,

    markup::ReviewStatus, takeoff::ConditionKind, units::MeasureKind, EditorAction, Tool,
};
use crate::domain::session::{StatusKind, UiState};

/// Menu label for a tool. `Select` has no markup kind, so it is named
/// explicitly; every other tool uses its kind label.
pub(crate) fn tool_label(tool: Tool) -> &'static str {
    project::tool_meta(tool).map(|m| m.label).unwrap_or("Tool")
}

/// Record `action` on `ui_state` when its menu entry is clicked.
fn action_button(ui: &mut Ui, ui_state: &mut UiState, action: EditorAction) {
    let mut enabled =
        action.is_enabled(ui_state.selected.len(), ui_state.style_clipboard.is_some());
    // Delete must be a real command, not a no-op: skip it entirely when every
    // selected markup is locked (full-app audit M7).
    if action == EditorAction::DeleteSelection && !ui_state.can_delete {
        enabled = false;
    }
    // Show the keyboard shortcut on the right when the action has one
    // (full-app audit M5).
    let mut button = egui::Button::new(action.label());
    if let Some(shortcut) = action.shortcut_hint() {
        button = button.shortcut_text(shortcut);
    }
    if ui.add_enabled(enabled, button).clicked() {
        ui_state.pending_action = Some(action);
        ui.close();
    }
}

/// Selection-dependent editing commands shared by the context menu and the
/// Edit menu (F-113–F-115).
pub(crate) fn draw_selection_commands(ui: &mut Ui, ui_state: &mut UiState) {
    for action in [
        EditorAction::DeleteSelection,
        EditorAction::Duplicate,
        EditorAction::ClearSelection,
        EditorAction::ToggleLock,
        EditorAction::SetAsDefault,
    ] {
        action_button(ui, ui_state, action);
    }

    ui.separator();

    for action in [EditorAction::CopyProperties, EditorAction::PasteProperties] {
        action_button(ui, ui_state, action);
    }

    ui.separator();

    ui.menu_button("Order", |ui| {
        for action in [
            EditorAction::BringForward,
            EditorAction::SendBackward,
            EditorAction::BringToFront,
            EditorAction::SendToBack,
        ] {
            action_button(ui, ui_state, action);
        }
    });

    ui.menu_button("Batch Status", |ui| {
        for status in ReviewStatus::ALL {
            action_button(ui, ui_state, EditorAction::BatchStatus(status));
        }
    });
}

/// Collect assignable conditions for the current selection.
/// Returns a vector of (condition_id, condition_name, condition_kind) for conditions
/// that accept at least one of the selected markups' measure kinds.
fn assignable_conditions(
    project: &project::Project,
    ui_state: &UiState,
) -> Vec<(uuid::Uuid, String, ConditionKind)> {
    let selected: Vec<uuid::Uuid> = ui_state.selected.iter().copied().collect();
    if selected.is_empty() {
        return Vec::new();
    }

    // Gather the distinct measure kinds in the selection
    let mut measure_kinds = std::collections::HashSet::new();
    for doc in &project.documents {
        for markup in &doc.markups {
            if selected.contains(&markup.id) {
                if let Some(mk) = markup.kind.measure_kind() {
                    measure_kinds.insert(mk);
                }
            }
        }
    }

    if measure_kinds.is_empty() {
        return Vec::new();
    }

    // Filter conditions that accept at least one of the selected measure kinds
    let accepts = |condition_kind: ConditionKind, mk: MeasureKind| {
        matches!(
            (condition_kind, mk),
            (ConditionKind::Linear, MeasureKind::Length)
                | (ConditionKind::Linear, MeasureKind::Diameter)
                | (ConditionKind::Linear, MeasureKind::Radius)
                | (ConditionKind::Area, MeasureKind::Area)
                | (ConditionKind::Perimeter, MeasureKind::Perimeter)
                | (ConditionKind::WallSurface, MeasureKind::Perimeter)
                | (ConditionKind::WallSurface, MeasureKind::Length)
                | (ConditionKind::Count, MeasureKind::Count)
        )
    };

    let mut conditions = Vec::new();
    for cond in &project.takeoff.conditions {
        if measure_kinds.iter().any(|mk| accepts(cond.kind, *mk)) {
            conditions.push((cond.id, cond.name.clone(), cond.kind));
        }
    }
    conditions
}

/// Draw the "Assign to condition" submenu in the context menu.
pub(crate) fn draw_assign_condition_menu(
    ui: &mut Ui,
    ui_state: &mut UiState,
    project: &project::Project,
) {
    let conditions = assignable_conditions(project, ui_state);
    if conditions.is_empty() {
        return;
    }

    // Check if any selected markup has a condition assigned
    let has_assigned = ui_state.selected.iter().any(|id| {
        for doc in &project.documents {
            if let Some(markup) = doc.markups.iter().find(|m| m.id == *id) {
                if markup.condition_id.is_some() {
                    return true;
                }
            }
        }
        false
    });

    ui.menu_button("Assign to condition", |ui| {
        for (cond_id, cond_name, cond_kind) in conditions {
            let label = format!("{} ({})", cond_name, cond_kind.label());
            // action_button already sets pending_action and closes
            if ui.button(&label).clicked() {
                ui_state.pending_action = Some(EditorAction::AssignToCondition(cond_id));
                ui.close();
            }
            // Add a small kind indicator - the action_button handles the click
        }

        if has_assigned {
            ui.separator();
            action_button(ui, ui_state, EditorAction::UnassignFromConditions);
        }
    });
}

/// Render the editor context menu, recording the chosen action on `ui_state`.
pub(crate) fn draw_editor_context_menu(
    ui: &mut Ui,
    ui_state: &mut UiState,
    project: &project::Project,
) {
    // Assign to condition submenu (R-7): show only for measure/count markups with assignable conditions
    draw_assign_condition_menu(ui, ui_state, project);

    // Tool submenu — reuses the F-601 shortcut keys for discoverability.
    ui.menu_button("Tool", |ui| {
        for tool in Tool::ALL {
            let selected = ui_state.active_tool == tool;
            let text = match tool.shortcut_key() {
                Some(key) => format!("{}\t{}", tool_label(tool), key.to_ascii_uppercase()),
                None => tool_label(tool).to_string(),
            };
            if ui.selectable_label(selected, text).clicked() {
                ui_state.active_tool = tool;
                ui_state.set_status(StatusKind::Info, format!("Tool: {}", tool_label(tool)));
                ui.close();
            }
        }
    });

    ui.separator();

    draw_selection_commands(ui, ui_state);

    ui.separator();

    // History and view actions. History actions are additionally gated on the
    // per-frame enablement snapshot (audit M19): with an empty stack Undo and
    // Redo are disabled, exactly like the Edit menu bar. The executor no-ops
    // where nothing applies.
    for (action, history_ok) in [
        (EditorAction::Undo, ui_state.can_undo),
        (EditorAction::Redo, ui_state.can_redo),
        (EditorAction::ZoomIn, true),
        (EditorAction::ZoomOut, true),
        (EditorAction::FitPage, true),
    ] {
        let enabled = history_ok
            && action.is_enabled(ui_state.selected.len(), ui_state.style_clipboard.is_some());
        if ui
            .add_enabled(enabled, egui::Button::new(action.label()))
            .clicked()
        {
            ui_state.pending_action = Some(action);
            ui.close();
        }
    }
}
