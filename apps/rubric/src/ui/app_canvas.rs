//! Canvas (central panel) orchestration.
//!
//! Extracted from `ui/app.rs` to reduce the god-file size.

use egui::Ui;

use crate::ui::app::RubricApp;

pub(crate) fn draw_canvas_panel(app: &mut RubricApp, ui: &mut Ui) {
    let prior_status = app.ui.status.clone();
    let show_minimap = app.ui.show_minimap;
    let mut need_snapshot = false;
    // Ensure the shared render worker exists (hoisted to RubricApp).
    RubricApp::ensure_render_worker(&mut app.render_worker, ui.ctx());
    egui::CentralPanel::default().show(ui, |ui| {
        // Issue #470: the page transform is relative to the canvas viewport,
        // not the window. Record the rect this frame paints into and anchor
        // the page origin just inside it (CANVAS_MARGIN leaves room for the
        // rulers drawn outside the page edge).
        let canvas_rect = ui.available_rect_before_wrap();
        app.ui.canvas_rect = canvas_rect;
        app.ui.canvas_size = canvas_rect.size();
        app.ui.page_origin =
            canvas_rect.min + egui::Vec2::splat(crate::ui::canvas_geom::CANVAS_MARGIN);
        // A document installed since the last frame is fitted here, now that
        // the rect is known, so the first painted frame is already fitted
        // (issue #470). Silent: no toast, no prefs write.
        if app.ui.pending_fit && canvas_rect.width() > 0.0 && canvas_rect.height() > 0.0 {
            app.ui.pending_fit = false;
            app.fit_page_to_canvas();
        }
        need_snapshot = crate::ui::canvas::draw_canvas(
            ui,
            app.history.current_mut(),
            &mut app.ui,
            &mut app.draw,
            &mut app.last_page_pos,
            &mut app.page_textures,
            &mut app.image_stamp_textures,
            &mut app.failed_page_textures,
            &mut app.bg_error,
            app.render_worker.as_ref(),
            &mut app.canvas_bg_pending,
            false, // is_export: show chrome in live editor
            show_minimap,
        );
    });
    // Drain completed background renders once per frame, after the panel closure.
    let drained = app
        .render_worker
        .as_ref()
        .map(|w| w.try_drain())
        .unwrap_or_default();
    for pixels in drained {
        app.route_render_result(pixels, ui.ctx());
    }
    if need_snapshot {
        let moved_a_selection = app.ui.move_changed;
        if let Some(before) = app.ui.move_before.take_if(|_| moved_a_selection) {
            // R4: rebuild proper history from the pre-drag stash — current
            // becomes [.., pre], then push(moved) yields [.., pre, moved],
            // so one undo restores every markup's pre-drag position.
            let moved = std::mem::replace(app.history.current_mut(), before);
            app.history.push(moved);
            app.ui.dirty = true;
        } else {
            // Not a committed selection move: drop any stale pre-drag stash
            // (zero-delta drag, resize, or a fresh draw gesture) and take a
            // normal snapshot.
            app.ui.move_before = None;
            if app.ui.status != prior_status {
                app.push_snapshot_quiet();
            } else {
                app.push_snapshot("drawing");
            }
        }
    }
}
