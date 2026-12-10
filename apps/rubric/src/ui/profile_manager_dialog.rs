//! Manage Profiles dialog (spec F-606, section 6.7).
//!
//! Lists profiles with name/type/modified columns, a preview area, search/filter,
//! and actions: New, Duplicate, Rename, Delete, Export, Import, Set Default.
//! Integrates with ProfileStore.

use crate::domain::profile::ProfileSummary;
use crate::domain::session::StatusKind;
use anyhow;
use cpui::{
    Button, Color, Dialog, FileDialog, FileDialogKind, FileFilter, IconName, Scroll, Side, Style,
    TableColumn, Ui,
};
use rfd::FileDialog as RfdFileDialog;

const OPEN_KEY: &str = "rubric.profile_manager.open";
const SEARCH_KEY: &str = "rubric.profile_manager.search";
/// Profile name awaiting its new name in the rename prompt (F-606 6.7).
const RENAME_KEY: &str = "rubric.profile_manager.rename";
/// Text buffer of the rename prompt.
const RENAME_INPUT_KEY: &str = "rubric.profile_manager.rename_input";

pub fn open(ui: &mut Ui) {
    ui.open_dialog("profile_manager");
}

pub fn draw(app: &mut crate::ui::app::RubricApp, ui: &mut Ui) {
    let mut open = true;
    let mut search = String::new();
    let mut close = false;
    let mut delete_target: Option<String> = None;
    // (old_name, new_name) confirmed by the rename prompt below.
    let mut rename_target: Option<(String, String)> = None;
    // Profile whose Rename button was pressed; drives the rename prompt.
    let mut rename_pending: Option<String> = None;
    let mut rename_input = String::new();
    let mut duplicate_target: Option<String> = None;
    let mut export_target: Option<String> = None;

    // Restore search from local state
    if let Some(saved) = ui.local("profile_manager_search", || String::new()) {
        search = saved;
    }

    let dialog = ui.dialog("profile_manager")
        .title("Manage Profiles")
        .side(Side::Center)
        .size(720.0, 420.0);

    dialog.children(|ui| {
        ui.row().gap(8).children(|ui| {
            ui.label("Search:");
            ui.text_input(&mut search).placeholder("Filter profiles...");
        });
        ui.separator();

        // Load profiles from ProfileStore
        let profiles = match app.profile_store.list_profiles() {
            Ok(p) => p,
            Err(e) => {
                ui.text(format!("Failed to load profiles: {}", e))
                    .text_color(ui.theme().danger);
                Vec::new()
            }
        };

        let filtered: Vec<&ProfileSummary> = profiles
            .iter()
            .filter(|p| {
                search.is_empty() || p.name.to_lowercase().contains(&search.to_lowercase())
            })
            .collect();

        ui.columns(2, |cols| {
            // List view
            cols[0].group(|ui| {
                let columns = [
                    TableColumn::new("Name"),
                    TableColumn::new("Type"),
                    TableColumn::new("Modified"),
                ];
                ui.table(&columns, filtered.len()).h_fill().show(|row, i| {
                    let p = filtered[i];
                    row.text(&p.name);
                    row.text(if p.predefined { "Predefined" } else { "Custom" });
                    let modified = p
                        .modified_at
                        .as_ref()
                        .map(|t| t.to_rfc3339())
                        .unwrap_or_else(|| "—".to_string());
                    row.text(&modified);
                    // Actions in the last column
                    let is_predefined = p.predefined;
                    row.cell(|ui| {
                        ui.row().gap(4).justify_end().children(|ui| {
                            if ui
                                .button("Rename")
                                .enabled(!is_predefined)
                                .clicked()
                            {
                                rename_pending = Some(p.name.clone());
                                rename_input = p.name.clone();
                            }
                            if ui
                                .button("Delete")
                                .enabled(!is_predefined)
                                .danger()
                                .clicked()
                            {
                                delete_target = Some(p.name.clone());
                            }
                            if ui.button("Duplicate").clicked() {
                                duplicate_target = Some(p.name.clone());
                            }
                            if ui.button("Export").clicked() {
                                export_target = Some(p.name.clone());
                            }
                        });
                    });
                });
            });
            // Preview area
            cols[1].group(|ui| {
                ui.heading("Preview");
                ui.label("Profile name, description, and layout summary");
                ui.label("(thumbnail rendering wired by domain layer)").muted();
            });
        });

        ui.separator();
        ui.row().gap(8).justify_end().children(|ui| {
            if ui.button("New").clicked() {
                crate::ui::save_profile_dialog::open(ui);
            }
            if ui.button("Import…").clicked() {
                if let Some(path) = RfdFileDialog::new()
                    .add_filter("Rubric Profile", &["rubric-profile"])
                    .pick_file()
                {
                    match app.profile_store.import_profile(&path) {
                        Ok(profile) => {
                            app.set_status(
                                StatusKind::Success,
                                format!("Imported profile '{}'", profile.name),
                            );
                        }
                        Err(e) => app.set_status(
                            StatusKind::Error,
                            format!("Import failed: {}", e),
                        ),
                    }
                }
            }
            if ui.button("Set Default").clicked() {
                if let Some(selected) = filtered.first() {
                    app.active_profile = selected.name.clone();
                    app.set_status(
                        StatusKind::Success,
                        format!("Default profile set to '{}'", selected.name),
                    );
                }
            }
            if ui.button("Close").clicked() {
                close = true;
            }
        });
        // Keyboard: Escape closes.
        if ui.key_pressed(cpui::Key::Escape) {
            close = true;
        }
    });

    // Rename prompt (small modal; opens from a row's Rename button). Confirm
    // is enabled only for a non-empty name that does not collide with an
    // existing profile.
    if let Some(old_name) = rename_pending.clone() {
        let mut confirm = false;
        let mut cancel = false;
        let rename_dialog = ui.dialog(&format!("rename_{}", old_name))
            .title(&format!("Rename '{}'", old_name))
            .side(Side::Center);
        rename_dialog.children(|ui| {
            ui.label("New name:");
            ui.text_input(&mut rename_input);
            let trimmed = rename_input.trim().to_string();
            let duplicate = !trimmed.is_empty()
                && trimmed != old_name
                && app.profile_store.load_profile(&trimmed).is_ok();
            if duplicate {
                ui.text("A profile with that name already exists.")
                    .text_color(ui.theme().warning);
            }
            ui.row().gap(8).justify_end().children(|ui| {
                if ui
                    .button("Rename")
                    .enabled(!trimmed.is_empty() && !duplicate)
                    .primary()
                    .clicked()
                {
                    confirm = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if confirm {
            rename_target = Some((old_name.clone(), rename_input.trim().to_string()));
            rename_pending = None;
            rename_input.clear();
        }
        if cancel {
            rename_pending = None;
            rename_input.clear();
        }
    }

    // Save search to local state
    ui.local_mut("profile_manager_search", || String::new(), |s| {
        *s = search;
    });

    if close {
        ui.close_dialog("profile_manager");
    }

    // Handle actions
    if let Some(name) = delete_target {
        match app.profile_store.delete_profile(&name) {
            Ok(()) => app.set_status(
                StatusKind::Success,
                format!("Deleted profile '{}'", name),
            ),
            Err(e) => app.set_status(
                StatusKind::Error,
                format!("Delete failed: {}", e),
            ),
        }
    }
    if let Some((old_name, new_name)) = rename_target {
        // Implemented via ProfileStore rename (delete + save with new name)
        match rename_profile(&mut app.profile_store, &old_name, &new_name) {
            Ok(()) => app.set_status(
                StatusKind::Success,
                format!("Renamed '{}' to '{}'", old_name, new_name),
            ),
            Err(e) => app.set_status(
                StatusKind::Error,
                format!("Rename failed: {}", e),
            ),
        }
    }
    if let Some(name) = duplicate_target {
        match duplicate_profile(&mut app.profile_store, &name) {
            Ok(new_name) => app.set_status(
                StatusKind::Success,
                format!("Duplicated '{}' as '{}'", name, new_name),
            ),
            Err(e) => app.set_status(
                StatusKind::Error,
                format!("Duplicate failed: {}", e),
            ),
        }
    }
    if let Some(name) = export_target {
        if let Err(e) = export_profile_dialog(&app.profile_store, &name) {
            app.set_status(
                StatusKind::Error,
                format!("Export failed: {}", e),
            );
        }
    }
}

fn rename_profile(
    store: &mut crate::data::profile_store::ProfileStore,
    old_name: &str,
    new_name: &str,
) -> anyhow::Result<()> {
    let mut profile = store.load_profile(old_name)?;
    profile.name = new_name.to_string();
    profile.is_predefined = false;
    store.delete_profile(old_name)?;
    store.save_profile(&profile)?;
    Ok(())
}

fn duplicate_profile(
    store: &mut crate::data::profile_store::ProfileStore,
    name: &str,
) -> anyhow::Result<String> {
    let mut profile = store.load_profile(name)?;
    let base = profile.name.clone();
    let mut new_name = format!("{} (copy)", base);
    let mut counter = 1;
    while store.load_profile(&new_name).is_ok() {
        new_name = format!("{} (copy {})", base, counter);
        counter += 1;
    }
    profile.name = new_name.clone();
    profile.is_predefined = false;
    store.save_profile(&profile)?;
    Ok(new_name)
}

fn export_profile_dialog(
    store: &crate::data::profile_store::ProfileStore,
    name: &str,
) -> anyhow::Result<()> {
    if let Some(path) = RfdFileDialog::new()
        .add_filter("Rubric Profile", &["rubric-profile"])
        .set_file_name(format!("{}.rubric-profile", name))
        .save_file()
    {
        store.export_profile(name, &path)?;
    }
    Ok(())
}