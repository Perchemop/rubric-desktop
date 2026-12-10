//! Panel Access Bar (F-607-T4) — left-edge vertical strip with auto-hide.
//!
//! The bar lists the app's panel groups as entries; clicking toggles the
//! panel, dragging starts a dock drag that the Split Wheel overlay
//! (`split_wheel.rs`) turns into a drop. Auto-hide collapses the bar to its
//! narrow form and expands it after a hover dwell.

use cpui::{Button, Sense, Style, Ui, Align};
use std::time::{Duration, Instant};

/// One entry rendered in the access bar.
#[derive(Debug, Clone)]
pub struct AccessBarEntry {
    /// Display name (expanded state).
    pub label: String,
    /// Compact form (collapsed state).
    pub short: String,
    /// Whether the panel is currently visible.
    pub visible: bool,
    /// Keyboard shortcut hint, e.g. "Ctrl+1".
    pub hint: String,
}

/// What the user did with the bar this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessBarAction {
    None,
    /// Entry `i` was clicked — toggle its panel.
    Toggled(usize),
    /// Entry `i` drag started — begin a dock drag for its panel.
    DragStarted(usize),
}

/// Auto-hide state and animation timing for the access bar.
pub struct PanelAccessBar {
    pub auto_hide: bool,
    pub expanded: bool,
    pub collapsed_width: f32,
    pub expanded_width: f32,
    pub anim_duration: Duration,
    pub hover_since: Option<Instant>,
}

impl Default for PanelAccessBar {
    fn default() -> Self {
        Self {
            auto_hide: false,
            expanded: true,
            collapsed_width: 32.0,
            expanded_width: 124.0,
            anim_duration: Duration::from_millis(150),
            hover_since: None,
        }
    }
}

impl PanelAccessBar {
    /// Width the bar wants this frame (drives the `Panel::left` reservation).
    pub fn width(&self) -> f32 {
        if self.auto_hide && !self.expanded {
            self.collapsed_width
        } else {
            self.expanded_width
        }
    }

    /// Render the bar. Returns what the user did; the caller applies it to the
    /// real panels (the bar itself holds no app state).
    pub fn show(&mut self, ui: &mut Ui, entries: &[AccessBarEntry]) -> AccessBarAction {
        let mut action = AccessBarAction::None;

        // Hover dwell expands the bar while auto-hide is on; moving the
        // pointer away collapses it again. The dwell is the 150 ms ease-out
        // window from the spec (AC-15).
        if self.auto_hide {
            let hovered = ui.is_hovered();
            if hovered {
                if self.hover_since.is_none() {
                    self.hover_since = Some(Instant::now());
                }
                if let Some(t) = self.hover_since {
                    if t.elapsed() >= self.anim_duration {
                        self.expanded = true;
                    }
                }
            } else {
                self.hover_since = None;
                self.expanded = false;
            }
        } else {
            self.hover_since = None;
            self.expanded = true;
        }

        ui.column().gap(4).children(|ui| {
            for (i, entry) in entries.iter().enumerate() {
                let label = if self.expanded {
                    entry.label.clone()
                } else {
                    entry.short.clone()
                };
                let btn = ui
                    .button(label)
                    .selected(entry.visible)
                    .w_fill()
                    .h(26.0)
                    .align(Align::Start);
                let resp = btn.response();
                if resp.clicked() {
                    action = AccessBarAction::Toggled(i);
                }
                if resp.dragged() {
                    action = AccessBarAction::DragStarted(i);
                }
                if self.expanded {
                    resp.tooltip(&format!("{} ({})", entry.label, entry.hint));
                } else {
                    resp.tooltip(&format!(
                        "{} — {} ({})",
                        entry.label, entry.hint, "click to toggle, drag to dock"
                    ));
                }
            }
        });

        // Right-click anywhere on the bar toggles auto-hide (AC-16).
        let bg_resp = ui
            .interact(Sense::click())
            .w_fill()
            .h_fill()
            .response();
        if bg_resp.secondary_clicked() {
            self.auto_hide = !self.auto_hide;
        }

        action
    }
}