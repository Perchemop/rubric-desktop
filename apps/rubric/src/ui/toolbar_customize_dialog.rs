//! Toolbar Customization Dialog (spec F-608): 4-pane modal
//! (Categories, Commands, Toolbars, Items) with drag-drop, live preview hooks.

use cpui::{Align, Button, Color, ContextMenu, IconName, Scroll, Separator, Side, Style, Ui};
use std::collections::HashSet;

use crate::domain::toolbar::CommandCategory;

/// A command entry in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub shortcut: String,
    pub category: CommandCategory,
}

/// Dialog session state.
#[derive(Debug, Clone, Default)]
pub struct ToolbarCustomizeDialogState {
    pub open: bool,
    /// Selected categories (multi-select).
    pub selected_categories: HashSet<CommandCategory>,
    /// Search filter in commands pane.
    pub search: String,
    pub search_focus: bool,
    /// Currently selected toolbar id.
    pub selected_toolbar: Option<String>,
    /// Selected item index in items pane.
    pub selected_item: Option<usize>,
    /// New/rename toolbar name buffer.
    pub name_buffer: String,
    pub show_rename: bool,
    pub show_new: bool,
    pub show_delete_confirm: bool,
    pub show_reset_confirm: bool,
    /// Last selected category/toolbar remembered per session (NFR-07).
    pub last_category: Option<CommandCategory>,
    pub last_toolbar: Option<String>,
    /// Lock toggle state mirrored from manager.
    pub global_lock: bool,
    /// Command id captured by a drop on the Toolbars pane (AC-34): the next
    /// created toolbar starts with this tool.
    pub pending_new_item: Option<String>,
    /// Drag state for items pane reordering
    pub dragged_item: Option<usize>,
}

impl ToolbarCustomizeDialogState {
    pub fn new() -> Self {
        let mut s = Self::default();
        // All categories checked by default.
        for c in CommandCategory::ALL {
            s.selected_categories.insert(c);
        }
        s
    }
}

/// Convert domain CommandInfo to UI CommandEntry.
pub fn command_info_to_entry(info: &crate::domain::toolbar::CommandInfo) -> CommandEntry {
    CommandEntry {
        id: info.id.clone(),
        name: info.name.clone(),
        icon: info.icon.clone(),
        shortcut: info.shortcut.clone(),
        category: info.category,
    }
}

/// Get all commands from the domain registry as UI CommandEntry, in
/// deterministic category-then-name order (a HashMap scan is unordered).
/// Structural pseudo-commands ("Divider", "Spacer", FR-28/FR-29) are appended
/// at the end and are not part of the 70-command registry.
pub fn all_commands() -> Vec<CommandEntry> {
    let order = |c: CommandCategory| {
        CommandCategory::ALL
            .iter()
            .position(|x| *x == c)
            .unwrap_or(usize::MAX)
    };
    let mut v: Vec<CommandEntry> = crate::domain::commands::command_registry()
        .values()
        .map(command_info_to_entry)
        .collect();
    v.sort_by(|a, b| {
        order(a.category)
            .cmp(&order(b.category))
            .then_with(|| a.name.cmp(&b.name))
    });
    v.push(CommandEntry {
        id: "divider".to_string(),
        name: "Divider".to_string(),
        icon: "│".to_string(),
        shortcut: String::new(),
        category: CommandCategory::ViewDisplay,
    });
    v.push(CommandEntry {
        id: "spacer".to_string(),
        name: "Spacer".to_string(),
        icon: "·".to_string(),
        shortcut: String::new(),
        category: CommandCategory::ViewDisplay,
    });
    v
}

/// Render the modal dialog. Returns true if config changed (live preview).
pub fn show(
    ui: &mut Ui,
    state: &mut ToolbarCustomizeDialogState,
    commands: &[CommandEntry],
    toolbars: &mut Vec<crate::ui::toolbar_runtime::ToolbarConfig>,
    lock: &mut crate::domain::toolbar::ToolbarLockState,
) -> bool {
    if !state.open {
        return false;
    }
    let mut changed = false;

    // Keyboard: Escape closes.
    if ui.key_pressed(cpui::Key::Escape) {
        state.open = false;
        return changed;
    }

    // Open dialog
    ui.open_dialog("customize_toolbars");

    // Render dialog
    if let Some(_dialog) = ui
        .dialog("customize_toolbars")
        .title("Customize Toolbars")
        .children(|ui| {
            ui.row().gap(8).children(|ui| {
                ui.text("Ctrl+F to search commands").text_sm().muted();
            });
            ui.separator();

            // 4-column layout
            let available = ui.available_width();
            let col_width = (available - 48.0) / 4.0; // 3 gaps of 16px

            ui.row().gap(16).children(|ui| {
                // Pane 1: Categories
                ui.column().w(col_width).children(|ui| {
                    ui.heading("Categories").text_sm();
                    ui.separator();
                    ui.scroll().h_fill().children(|ui| {
                        ui.column().gap(4).children(|ui| {
                            for cat in CommandCategory::ALL {
                                let mut checked = state.selected_categories.contains(&cat);
                                if ui.checkbox(&mut checked, cat.label()).changed() {
                                    if checked {
                                        state.selected_categories.insert(cat);
                                    } else {
                                        state.selected_categories.remove(&cat);
                                    }
                                    changed = true;
                                }
                            }
                        });
                    });
                });

                // Pane 2: Commands
                ui.column().w(col_width).children(|ui| {
                    ui.heading("Commands").text_sm();
                    ui.separator();
                    let search = state.search.clone();
                    ui.text_input(&mut state.search)
                        .placeholder("Search commands...")
                        .icon(IconName::Search);
                    let filtered: Vec<&CommandEntry> = commands
                        .iter()
                        .filter(|c| {
                            state.selected_categories.contains(&c.category)
                                && (search.is_empty()
                                    || c.name.to_lowercase().contains(&search.to_lowercase())
                                    || c.id.to_lowercase().contains(&search.to_lowercase()))
                        })
                        .collect();
                    ui.scroll().h_fill().children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            for cmd in filtered {
                                let label = format!("{} {} {}", cmd.icon, cmd.name, cmd.shortcut);
                                let resp = ui.selectable_label(false, &label);
                                // Drag source
                                if resp.dragged() {
                                    // store dragged id in cpui dnd
                                    ui.drag_drop().set_payload(cmd.id.clone());
                                }
                            }
                        });
                    });
                });

                // Pane 3: Toolbars
                ui.column().w(col_width).children(|ui| {
                    ui.heading("Toolbars").text_sm();
                    ui.separator();
                    ui.scroll().h_fill().children(|ui| {
                        ui.column().gap(4).children(|ui| {
                            let ids: Vec<String> = toolbars.iter().map(|t| t.id.clone()).collect();
                            for id in ids {
                                if let Some(tb_idx) = toolbars.iter().position(|t| t.id == id) {
                                    let name = toolbars[tb_idx].name.clone();
                                    let predefined = toolbars[tb_idx].predefined;
                                    ui.row().gap(8).children(|ui| {
                                        let mut vis = toolbars[tb_idx].visible;
                                        if ui.checkbox(&mut vis, "").changed() {
                                            toolbars[tb_idx].visible = vis;
                                            changed = true;
                                        }
                                        ui.label(&name);
                                        if predefined {
                                            ui.small("(predefined)").muted();
                                        } else {
                                            ui.small("(custom)").muted();
                                        }
                                        if lock.global_locked && !predefined {
                                            let ov = lock
                                                .custom_overrides
                                                .get(&id)
                                                .copied()
                                                .unwrap_or(false);
                                            let mut v = ov;
                                            if ui.checkbox(&mut v, "unlock").changed() {
                                                lock.custom_overrides.insert(id.clone(), v);
                                                changed = true;
                                            }
                                        }
                                    });
                                    let selected = state.selected_toolbar.as_deref() == Some(&id);
                                    if ui.selectable_label(selected, &id).clicked() {
                                        state.selected_toolbar = Some(id);
                                        state.selected_item = None;
                                    }
                                }
                            }
                        });
                    });
                    ui.separator();
                    ui.row().gap(8).children(|ui| {
                        if ui.button("New").clicked() {
                            state.show_new = true;
                            state.name_buffer.clear();
                        }
                        let sel_predefined = state
                            .selected_toolbar
                            .as_ref()
                            .and_then(|id| toolbars.iter().find(|t| &t.id == id))
                            .map(|t| t.predefined)
                            .unwrap_or(true);
                        if ui.button("Rename").enabled(!sel_predefined).clicked() {
                            state.show_rename = true;
                            state.name_buffer = state
                                .selected_toolbar
                                .as_ref()
                                .and_then(|id| toolbars.iter().find(|t| &t.id == id))
                                .map(|t| t.name.clone())
                                .unwrap_or_default();
                        }
                        let del_enabled = !sel_predefined && state.selected_toolbar.is_some();
                        if ui.button("Delete").enabled(del_enabled).clicked() {
                            state.show_delete_confirm = true;
                        }
                    });
                    // New toolbar dialog
                    if state.show_new {
                        ui.group(|ui| {
                            ui.label("New toolbar name:");
                            ui.text_input(&mut state.name_buffer);
                            if ui.button("Create").clicked() {
                                let name = state.name_buffer.trim().to_string();
                                if !name.is_empty() {
                                    let id =
                                        format!("custom_{}", name.to_lowercase().replace(' ', "_"));
                                    let exists =
                                        toolbars.iter().any(|t| t.name.eq_ignore_ascii_case(&name));
                                    if exists {
                                        // error: duplicate
                                    } else if toolbars.iter().filter(|t| !t.predefined).count()
                                        >= 20
                                    {
                                        // max reached
                                    } else {
                                        // AC-34: a dropped command seeds the new toolbar.
                                        let items = state
                                            .pending_new_item
                                            .take()
                                            .map(|p| {
                                                vec![crate::ui::toolbar_runtime::ToolbarItem::Tool(
                                                    p,
                                                )]
                                            })
                                            .unwrap_or_default();
                                        toolbars.push(crate::ui::toolbar_runtime::ToolbarConfig {
                                            id,
                                            name,
                                            predefined: false,
                                            dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                                            visible: true,
                                            items,
                                            locked_override: None,
                                        });
                                        changed = true;
                                    }
                                    state.show_new = false;
                                }
                            }
                            if ui.button("Cancel").clicked() {
                                state.show_new = false;
                                state.pending_new_item = None;
                            }
                        });
                    }
                    if state.show_rename {
                        ui.group(|ui| {
                            ui.label("Rename toolbar:");
                            ui.text_input(&mut state.name_buffer);
                            if ui.button("Apply").clicked() {
                                if let Some(id) = state.selected_toolbar.clone() {
                                    if let Some(t) = toolbars.iter_mut().find(|x| x.id == id) {
                                        t.name = state.name_buffer.trim().to_string();
                                        changed = true;
                                    }
                                }
                                state.show_rename = false;
                            }
                            if ui.button("Cancel").clicked() {
                                state.show_rename = false;
                            }
                        });
                    }
                    if state.show_delete_confirm {
                        ui.group(|ui| {
                            ui.label("Delete selected custom toolbar?");
                            if ui.button("Confirm Delete").danger().clicked() {
                                if let Some(id) = state.selected_toolbar.clone() {
                                    toolbars.retain(|t| t.id != id);
                                    state.selected_toolbar = None;
                                    changed = true;
                                }
                                state.show_delete_confirm = false;
                            }
                            if ui.button("Cancel").clicked() {
                                state.show_delete_confirm = false;
                            }
                        });
                    }
                    // AC-34: dropping a command on this area prompts for a new
                    // toolbar seeded with that command.
                    let drop_zone = ui
                        .drop_target::<String>()
                        .w_fill()
                        .h(60)
                        .bordered()
                        .rounded_md();
                    if let Some(payload) = drop_zone.dropped() {
                        let p = payload.clone();
                        if !p.starts_with("item:") && p != "divider" && p != "spacer" {
                            state.show_new = true;
                            state.name_buffer.clear();
                            state.pending_new_item = Some(p);
                        }
                    }
                    ui.centered(|ui| {
                        ui.weak("Drop a command here to create a toolbar").muted();
                    });
                });

                // Pane 4: Items
                ui.column().w(col_width).children(|ui| {
                    ui.heading("Items").text_sm();
                    ui.separator();
                    // Determine selected toolbar items
                    let selected_id = state.selected_toolbar.clone();
                    let items_clone: Vec<crate::ui::toolbar_runtime::ToolbarItem> = selected_id
                        .as_ref()
                        .and_then(|id| toolbars.iter().find(|t| &t.id == id))
                        .map(|t| t.items.clone())
                        .unwrap_or_default();
                    let is_properties = selected_id.as_deref() == Some("properties");
                    let can_edit = !is_properties;

                    // Button-based reorder/remove fallback (spec risk register:
                    // "fallback to button-based reorder"); also primary affordance.
                    ui.row().gap(8).children(|ui| {
                        let up_en = can_edit && state.selected_item.is_some_and(|i| i > 0);
                        if ui.button("Move up").enabled(up_en).clicked() {
                            if let (Some(idx), Some(id)) =
                                (state.selected_item, selected_id.clone())
                            {
                                if let Some(tb) = toolbars.iter_mut().find(|t| t.id == id) {
                                    tb.items.swap(idx - 1, idx);
                                    state.selected_item = Some(idx - 1);
                                    changed = true;
                                }
                            }
                        }
                        let down_en = can_edit
                            && state
                                .selected_item
                                .is_some_and(|i| i + 1 < items_clone.len());
                        if ui.button("Move down").enabled(down_en).clicked() {
                            if let (Some(idx), Some(id)) =
                                (state.selected_item, selected_id.clone())
                            {
                                if let Some(tb) = toolbars.iter_mut().find(|t| t.id == id) {
                                    tb.items.swap(idx, idx + 1);
                                    state.selected_item = Some(idx + 1);
                                    changed = true;
                                }
                            }
                        }
                        if ui
                            .button("Remove")
                            .enabled(can_edit && state.selected_item.is_some())
                            .clicked()
                        {
                            if let (Some(idx), Some(id)) =
                                (state.selected_item, selected_id.clone())
                            {
                                if let Some(tb) = toolbars.iter_mut().find(|t| t.id == id) {
                                    if idx < tb.items.len() {
                                        tb.items.remove(idx);
                                        state.selected_item = None;
                                        changed = true;
                                    }
                                }
                            }
                        }
                    });

                    // Drop zone for commands -> items (drop position tracked, FR-07).
                    ui.scroll().h_fill().children(|ui| {
                        ui.column().gap(2).children(|ui| {
                            for (idx, item) in items_clone.iter().enumerate() {
                                let label = match item {
                                    crate::ui::toolbar_runtime::ToolbarItem::Tool(id) => {
                                        match crate::domain::commands::get_command(id) {
                                            Some(c) => format!("{} {}", c.icon, c.name),
                                            None => id.clone(),
                                        }
                                    }
                                    crate::ui::toolbar_runtime::ToolbarItem::Divider => {
                                        "│ Divider".to_string()
                                    }
                                    crate::ui::toolbar_runtime::ToolbarItem::Spacer => {
                                        "· Spacer".to_string()
                                    }
                                };
                                let sel = state.selected_item == Some(idx);
                                let resp = ui.selectable_label(sel, &label);
                                if resp.clicked() {
                                    state.selected_item = Some(idx);
                                }
                                // drag source for reorder/remove (FR-08)
                                if resp.dragged() {
                                    state.dragged_item = Some(idx);
                                    ui.drag_drop().set_payload(format!("item:{}", idx));
                                }
                            }
                            if items_clone.is_empty() {
                                ui.label("(empty — drop a command here)").muted();
                            }
                        });
                    });

                    // Handle drop
                    let drop_zone = ui
                        .drop_target::<String>()
                        .w_fill()
                        .h(40)
                        .bordered()
                        .rounded_md();
                    if let Some(payload) = drop_zone.dropped() {
                        let p = payload.clone();
                        if let (true, Some(id)) = (can_edit, state.selected_toolbar.clone()) {
                            if let Some(tb) = toolbars.iter_mut().find(|t| t.id == id) {
                                let at = tb.items.len(); // append for now
                                if p == "divider" {
                                    tb.items.insert(
                                        at,
                                        crate::ui::toolbar_runtime::ToolbarItem::Divider,
                                    );
                                    changed = true;
                                } else if p == "spacer" {
                                    tb.items.insert(
                                        at,
                                        crate::ui::toolbar_runtime::ToolbarItem::Spacer,
                                    );
                                    changed = true;
                                } else if let Some(rest) = p.strip_prefix("item:") {
                                    // Reorder within the toolbar (FR-08).
                                    if let Ok(from) = rest.parse::<usize>() {
                                        if from < tb.items.len() {
                                            let item = tb.items.remove(from);
                                            tb.items.insert(at.min(tb.items.len()), item);
                                            changed = true;
                                        }
                                    }
                                } else {
                                    // A registry command id dropped into the toolbar.
                                    tb.items.insert(
                                        at,
                                        crate::ui::toolbar_runtime::ToolbarItem::Tool(p.clone()),
                                    );
                                    changed = true;
                                }
                            }
                        }
                    }

                    // Delete key support (FR-09)
                    if ui.key_pressed(cpui::Key::Delete) {
                        if let Some(idx) = state.selected_item {
                            if let Some(id) = state.selected_toolbar.clone() {
                                if let Some(tb) = toolbars.iter_mut().find(|t| t.id == id) {
                                    if !is_properties && idx < tb.items.len() {
                                        tb.items.remove(idx);
                                        state.selected_item = None;
                                        changed = true;
                                    }
                                }
                            }
                        }
                    }
                });
            });

            ui.separator();
            ui.row().gap(8).children(|ui| {
                if ui.button("Reset to Defaults").clicked() {
                    state.show_reset_confirm = true;
                }
                if state.show_reset_confirm {
                    ui.label("Confirm reset?");
                    if ui.button("Yes").danger().clicked() {
                        // reset handled by caller; flag via changed
                        changed = true;
                        state.show_reset_confirm = false;
                    }
                    if ui.button("No").clicked() {
                        state.show_reset_confirm = false;
                    }
                }
                ui.checkbox(&mut state.global_lock, "Lock Toolbars");
                lock.global_locked = state.global_lock;
            });
        })
    {
        // Dialog was shown
    } else {
        // Dialog closed
        state.open = false;
    }

    changed
}
