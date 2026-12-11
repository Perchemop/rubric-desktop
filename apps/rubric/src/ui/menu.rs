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

use cpui::{Key, KeyCode, Mods, Shortcut, Ui};

use crate::domain::project;
use crate::domain::{
    markup::ReviewStatus,
    session::{StatusKind, UiState},
    takeoff::ConditionKind,
    units::MeasureKind,
    EditorAction, Tool,
};

/// Menu label for a tool. `Select` has no markup kind, so it is named
/// explicitly; every other tool uses its kind label.
pub(crate) fn tool_label(tool: Tool) -> &'static str {
    project::tool_meta(tool).map(|m| m.label).unwrap_or("Tool")
}

/// Convert a shortcut hint string (e.g. "Ctrl+Z", "Del") to a cpui `Shortcut`.
fn parse_shortcut_hint(hint: &str) -> Option<Shortcut> {
    let hint = hint.trim();
    if hint.is_empty() {
        return None;
    }
    // Parse modifiers and key
    let parts: Vec<&str> = hint.split('+').collect();
    if parts.is_empty() {
        return None;
    }
    let key_part = parts.last().unwrap().trim();
    let mut mods = Mods::default();
    for part in &parts[..parts.len() - 1] {
        match part.trim().to_lowercase().as_str() {
            "ctrl" | "control" => mods.ctrl = true,
            "cmd" | "command" | "mod" | "super" => mods.cmd = true,
            "shift" => mods.shift = true,
            "alt" | "option" => mods.alt = true,
            _ => {}
        }
    }
    let key_code = match key_part.to_lowercase().as_str() {
        "del" | "delete" => KeyCode::Named(Key::Delete),
        "z" => KeyCode::Char('z'),
        "y" => KeyCode::Char('y'),
        "d" => KeyCode::Char('d'),
        "a" => KeyCode::Char('a'),
        "c" => KeyCode::Char('c'),
        "v" => KeyCode::Char('v'),
        "x" => KeyCode::Char('x'),
        "s" => KeyCode::Char('s'),
        "n" => KeyCode::Char('n'),
        "o" => KeyCode::Char('o'),
        "p" => KeyCode::Char('p'),
        "q" => KeyCode::Char('q'),
        "u" => KeyCode::Char('u'),
        "h" => KeyCode::Char('h'),
        "r" => KeyCode::Char('r'),
        "m" => KeyCode::Char('m'),
        "t" => KeyCode::Char('t'),
        "k" => KeyCode::Char('k'),
        "1" => KeyCode::Char('1'),
        "2" => KeyCode::Char('2'),
        "3" => KeyCode::Char('3'),
        "4" => KeyCode::Char('4'),
        "5" => KeyCode::Char('5'),
        "6" => KeyCode::Char('6'),
        "7" => KeyCode::Char('7'),
        "8" => KeyCode::Char('8'),
        "9" => KeyCode::Char('9'),
        "0" => KeyCode::Char('0'),
        "f1" => KeyCode::Named(Key::F1),
        "f2" => KeyCode::Named(Key::F2),
        "f3" => KeyCode::Named(Key::F3),
        "f4" => KeyCode::Named(Key::F4),
        "f5" => KeyCode::Named(Key::F5),
        "f6" => KeyCode::Named(Key::F6),
        "f7" => KeyCode::Named(Key::F7),
        "f8" => KeyCode::Named(Key::F8),
        "f9" => KeyCode::Named(Key::F9),
        "f10" => KeyCode::Named(Key::F10),
        "f11" => KeyCode::Named(Key::F11),
        "f12" => KeyCode::Named(Key::F12),
        "enter" => KeyCode::Named(Key::Enter),
        "escape" | "esc" => KeyCode::Named(Key::Escape),
        "tab" => KeyCode::Named(Key::Tab),
        "space" => KeyCode::Named(Key::Space),
        "backspace" => KeyCode::Named(Key::Backspace),
        "up" => KeyCode::Named(Key::Up),
        "down" => KeyCode::Named(Key::Down),
        "left" => KeyCode::Named(Key::Left),
        "right" => KeyCode::Named(Key::Right),
        "home" => KeyCode::Named(Key::Home),
        "end" => KeyCode::Named(Key::End),
        "pageup" => KeyCode::Named(Key::PageUp),
        "pagedown" => KeyCode::Named(Key::PageDown),
        _ if key_part.len() == 1 => {
            KeyCode::Char(key_part.chars().next().unwrap().to_ascii_lowercase())
        }
        _ => return None,
    };
    Some(Shortcut {
        mods,
        key: key_code,
    })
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
    let mut item = ui.menu_item(action.label());
    if let Some(shortcut_hint) = action.shortcut_hint() {
        if let Some(shortcut) = parse_shortcut_hint(shortcut_hint) {
            item = item.shortcut(shortcut);
        }
    }
    if item.disabled(!enabled).clicked() {
        ui_state.pending_action = Some(action);
        // Menu closes automatically when an item is chosen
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

    ui.menu_separator();

    for action in [EditorAction::CopyProperties, EditorAction::PasteProperties] {
        action_button(ui, ui_state, action);
    }

    ui.menu_separator();

    ui.submenu("Order").children(|ui| {
        for action in [
            EditorAction::BringForward,
            EditorAction::SendBackward,
            EditorAction::BringToFront,
            EditorAction::SendToBack,
        ] {
            action_button(ui, ui_state, action);
        }
    });

    ui.submenu("Batch Status").children(|ui| {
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

    ui.submenu("Assign to condition").children(|ui| {
        for (cond_id, cond_name, cond_kind) in conditions {
            let label = format!("{} ({})", cond_name, cond_kind.label());
            // action_button already sets pending_action and closes
            if ui.menu_item(label).clicked() {
                ui_state.pending_action = Some(EditorAction::AssignToCondition(cond_id));
                // Menu closes automatically when an item is chosen
            }
            // Add a small kind indicator - the action_button handles the click
        }

        if has_assigned {
            ui.menu_separator();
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
    ui.submenu("Tool").children(|ui| {
        for tool in Tool::ALL {
            let selected = ui_state.active_tool == tool;
            let text = match tool.shortcut_key() {
                Some(key) => format!("{}\t{}", tool_label(tool), key.to_ascii_uppercase()),
                None => tool_label(tool).to_string(),
            };
            // Convert the single-key shortcut to a cpui Shortcut (no modifiers)
            let shortcut = tool.shortcut_key().map(|k| Shortcut::new(k));
            let mut item = ui.menu_item(text);
            if let Some(sc) = shortcut {
                item = item.shortcut(sc);
            }
            if item.checked(selected).clicked() {
                ui_state.active_tool = tool;
                ui_state.set_status(StatusKind::Info, format!("Tool: {}", tool_label(tool)));
                // Menu closes automatically when an item is chosen
            }
        }
    });

    ui.menu_separator();

    draw_selection_commands(ui, ui_state);

    ui.menu_separator();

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
        let mut item = ui.menu_item(action.label());
        if let Some(shortcut_hint) = action.shortcut_hint() {
            if let Some(shortcut) = parse_shortcut_hint(shortcut_hint) {
                item = item.shortcut(shortcut);
            }
        }
        if item.disabled(!enabled).clicked() {
            ui_state.pending_action = Some(action);
            // Menu closes automatically when an item is chosen
        }
    }
}
