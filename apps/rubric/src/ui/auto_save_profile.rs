//! Auto-save on close logic (spec F-606, section 6.9).
//!
//! Setting: `auto_save_profile: Option<bool>` (None = unprompted, Some(true) = yes, Some(false) = no).
//! First close prompts with Yes / No / Don't Ask Again. Preference persisted in AppSettings.

use crate::data::profile_store::build_profile_from_state;
use crate::domain::panel::PanelLayout;
use crate::domain::profile::MeasurementDefaults;
use crate::domain::CanvasSettings;
use eframe::egui;

/// Key for auto-save preference in settings.
const AUTO_SAVE_KEY: &str = "auto_save_profile";

/// Get the auto-save preference from settings.
pub fn preference(settings: &crate::domain::project::Settings) -> Option<bool> {
    settings.auto_save_profile
}

/// Set the auto-save preference in settings.
pub fn set_preference(settings: &mut crate::domain::project::Settings, value: Option<bool>) {
    settings.auto_save_profile = value;
}

/// Trigger the auto-save prompt on next close.
pub fn prompt_on_close(settings: &mut crate::domain::project::Settings) {
    settings.show_auto_save_prompt = true;
}

/// Draw the auto-save prompt dialog.
pub fn draw(app: &mut crate::ui::app::RubricApp, ctx: &egui::Context) {
    if !app.settings.show_auto_save_prompt {
        return;
    }

    let mut open = true;
    let mut choice: Option<Option<bool>> = None;

    let mut window_open = open;
    egui::Window::new("Update active profile?")
        .open(&mut window_open)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label("Update active profile with current layout?");
            ui.horizontal(|ui| {
                if ui.button("Yes").clicked() {
                    choice = Some(Some(true));
                }
                if ui.button("No").clicked() {
                    choice = Some(Some(false));
                }
                if ui.button("Don't Ask Again").clicked() {
                    choice = Some(None);
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                window_open = false;
            }
        });
    open = window_open;

    if let Some(c) = choice {
        match c {
            Some(true) => {
                // Auto-save enabled: serialize current UI state to active profile
                let profile = build_profile_from_state(
                    app.active_profile.clone(),
                    "Auto-saved on close".to_string(),
                    app.panel_manager.serialize_layout(),
                    Some(app.toolbar_manager.to_profile_config()),
                    app.theme,
                    app.measurement_defaults(),
                    app.canvas_settings(),
                );
                if let Err(e) = app.profile_store.save_profile(&profile) {
                    app.set_status(
                        crate::ui::app::StatusKind::Error,
                        format!("Auto-save failed: {}", e),
                    );
                }
                set_preference(&mut app.settings, Some(true));
            }
            Some(false) => {
                set_preference(&mut app.settings, Some(false));
            }
            None => {
                // "Don't Ask Again" => remember preference disabled.
                set_preference(&mut app.settings, Some(false));
            }
        }
        app.settings.show_auto_save_prompt = false;
    }

    if !open {
        app.settings.show_auto_save_prompt = false;
    }
}
