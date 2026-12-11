//! Inspector panel orchestration.
//!
//! Extracted from `ui/app.rs` to reduce the god-file size.

use cpui::Ui;

use crate::ui::app::RubricApp;
use crate::ui::menu;

pub(crate) fn draw_inspector_panel(app: &mut RubricApp, ui: &mut Ui) -> bool {
    let mut inspector_mutated = false;
    if !app.ui_state.focus_mode {
        // TODO: implement cpui panel API
        // ui.panel_right("inspector")
        //     .default_size(280.0)
        //     .min_size(240.0)
        //     .max_size(480.0)
        //     .resizable(true)
        //     .show(ui, |ui| {
        //         inspector_mutated = crate::ui::inspector::draw_inspector(
        //             ui,
        //             app.history.current_mut(),
        //             &mut app.ui_state,
        //             &mut app.comment_text,
        //         );
        //     });
    }
    inspector_mutated
}
