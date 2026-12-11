//! Save Profile dialog (spec F-606, section 6.8).
//!
//! Saves current UI layout to a new profile via ProfileStore.

use crate::data::profile_store::build_profile_from_state;
use crate::domain::panel::PanelLayout;
use crate::domain::profile::MeasurementDefaults;
use crate::domain::CanvasSettings;
use cpui::{Button, Dialog, Side, Ui};

const OPEN_KEY: &str = "rubric.save_profile.open";
const NAME_KEY: &str = "rubric.save_profile.name";
const DESC_KEY: &str = "rubric.save_profile.desc";
const ACTIVE_KEY: &str = "rubric.save_profile.active";

pub fn open(ui: &mut Ui) {
    ui.open_dialog("save_profile");
}

pub fn draw(app: &mut crate::ui::app::RubricApp, ui: &mut Ui) {
    let mut open = true;
    let mut name = String::new();
    let mut desc = String::new();
    let mut active = true;

    // Restore from local state
    name = ui.local("save_profile_name", || String::new());
    desc = ui.local("save_profile_desc", || String::new());
    active = ui.local("save_profile_active", || true);

    let mut close = false;
    let mut commit = false;

    let dialog = ui
        .dialog("save_profile")
        .title("Save Profile")
        .side(Side::Center)
        .size(420.0, 260.0)
        .resizable(false);

    dialog.children(|ui| {
        if ui.key_pressed(cpui::Key::Escape) {
            close = true;
        }
        ui.label("Name (max 64 chars)");
        ui.text_input(&mut name).w(320.0).char_limit(64);
        let name_trimmed = name.trim();
        let name_empty = name_trimmed.is_empty();
        let name_too_long = name_trimmed.chars().count() > 64;
        if name_empty {
            ui.small("Name cannot be empty")
                .text_color(ui.theme().danger);
        }
        if name_too_long {
            ui.small("Name exceeds 64 characters")
                .text_color(ui.theme().danger);
        }

        ui.label("Description (optional, max 256 chars)");
        ui.text_input(&mut desc).w(320.0).multiline(3);
        if desc.chars().count() > 256 {
            ui.small("Description exceeds 256 characters")
                .text_color(ui.theme().danger);
        }

        ui.checkbox(&mut active, "Set as active profile");

        ui.separator();
        ui.label("Layout preview: current panels, toolbars, theme, measurement defaults.");

        ui.separator();
        ui.row().gap(8).justify_end().children(|ui| {
            let can_commit = !name_empty && !name_too_long && desc.chars().count() <= 256;
            if ui.button("OK").enabled(can_commit).primary().clicked() {
                commit = true;
            }
            if ui.button("Cancel").clicked() {
                close = true;
            }
        });
    });

    // Save to local state
    ui.local_mut("save_profile_name", || String::new(), |s| *s = name.clone());
    ui.local_mut("save_profile_desc", || String::new(), |s| *s = desc.clone());
    ui.local_mut("save_profile_active", || true, |s| *s = active);

    if commit {
        // Build profile from current UI state
        // Note: Toolbar profile config not yet integrated; passing None for now
        let profile = build_profile_from_state(
            name.clone(),
            desc.clone(),
            PanelLayout::default(), // Panel layout (not yet integrated)
            None,                   // Toolbar profile config (not yet integrated)
            app.theme,
            MeasurementDefaults::default(),
            CanvasSettings::default(),
        );

        if let Err(e) = app.profile_store.save_profile(&profile) {
            app.set_status(StatusKind::Error, format!("Save failed: {}", e));
        } else if active {
            // Set as active profile
            app.active_profile = name.clone();
            app.set_status(
                StatusKind::Success,
                format!(
                    "Profile '{}' saved{}",
                    name,
                    if active { " and set active" } else { "" }
                ),
            );
        }

        close = true;
    }

    if close {
        ui.close_dialog("save_profile");
    }
}
