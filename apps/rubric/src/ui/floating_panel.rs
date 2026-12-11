//! Floating panel windows — Windowed (native decorations) and Overlay (frameless,
//! always-on-top) modes.

// Floating panel windows — Windowed (native decorations) and Overlay (frameless,
// always-on-top) modes.

use crate::domain::workspace::PanelId;
use cpui::{Button, Dialog, Side, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatMode {
    Windowed,
    Overlay,
}

#[derive(Debug, Clone)]
pub struct FloatingPanelState {
    pub panel: PanelId,
    pub mode: FloatMode,
    pub pos: (f32, f32),
    pub size: (f32, f32),
    pub open: bool,
}

impl Default for FloatingPanelState {
    fn default() -> Self {
        Self {
            panel: PanelId::Properties,
            mode: FloatMode::Windowed,
            pos: (100.0, 100.0),
            size: (320.0, 240.0),
            open: false,
        }
    }
}

pub struct FloatingPanelWindow {
    pub state: FloatingPanelState,
}

impl FloatingPanelWindow {
    pub fn new(panel: PanelId) -> Self {
        Self {
            state: FloatingPanelState {
                panel,
                open: true,
                ..FloatingPanelState::default()
            },
        }
    }

    pub fn toggle_mode(&mut self) {
        self.state.mode = match self.state.mode {
            FloatMode::Windowed => FloatMode::Overlay,
            FloatMode::Overlay => FloatMode::Windowed,
        };
    }

    /// Render the floating window. Returns true if still open.
    pub fn show(&mut self, ui: &mut Ui, ui_content: impl FnOnce(&mut Ui)) -> bool {
        if !self.state.open {
            return false;
        }
        let mut open = self.state.open;
        let title = self.state.panel.to_string();

        let dialog = ui
            .dialog(&format!("floating_{}", self.state.panel))
            .title(&title)
            .side(Side::Center)
            .size(self.state.size.0, self.state.size.1);

        let mut should_close = false;
        dialog.children(|ui| {
            ui.row().gap(8).children(|ui| {
                ui.label(&title);
                if ui.small_button("Mode").clicked() {
                    self.toggle_mode();
                }
                if ui.small_button("Close").clicked() {
                    should_close = true;
                }
            });
            ui.separator();
            ui_content(ui);
        });

        if should_close {
            open = false;
        }
        self.state.open = open;
        open
    }

},
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatMode {
    Windowed,
    Overlay,
}

#[derive(Debug, Clone)]
pub struct FloatingPanelState {
    pub panel: PanelId,
    pub mode: FloatMode,
    pub pos: (f32, f32),
    pub size: (f32, f32),
    pub open: bool,
}

impl Default for FloatingPanelState {
    fn default() -> Self {
        Self {
            panel: PanelId::Properties,
            mode: FloatMode::Windowed,
            pos: cpui::Pos2::new(100.0, 100.0),
            size: Vec2::new(320.0, 240.0),
            open: false,
        }
    }
}

pub struct FloatingPanelWindow {
    pub state: FloatingPanelState,
}

impl FloatingPanelWindow {
    pub fn new(panel: PanelId) -> Self {
        Self {
            state: FloatingPanelState {
                panel,
                open: true,
                ..FloatingPanelState::default()
            },
        }
    }

    pub fn toggle_mode(&mut self) {
        self.state.mode = match self.state.mode {
            FloatMode::Windowed => FloatMode::Overlay,
            FloatMode::Overlay => FloatMode::Windowed,
        };
    }

    /// Render the floating window. Returns true if still open.
    pub fn show(&mut self, ui: &mut Ui, ui_content: impl FnOnce(&mut Ui)) -> bool {
        if !self.state.open {
            return false;
        }
        let mut open = self.state.open;
        let title = self.state.panel.to_string();

        let dialog = ui
            .dialog(&format!("floating_{}", self.state.panel))
            .title(&title)
            .side(Side::Center)
            .size(self.state.size.x, self.state.size.y);

        if self.state.mode == FloatMode::Overlay {
            // For overlay mode, we'd use a sheet or drawer
            // For now, just use a dialog without title bar
        }

        let mut should_close = false;
        dialog.children(|ui| {
            ui.row().gap(8).children(|ui| {
                ui.label(&title);
                if ui.small_button("Mode").clicked() {
                    self.toggle_mode();
                }
                if ui.small_button("Close").clicked() {
                    should_close = true;
                }
            });
            ui.separator();
            ui_content(ui);
        });

        if should_close {
            open = false;
        }
        self.state.open = open;
        open
    }
}
