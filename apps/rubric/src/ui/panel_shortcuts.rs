//! Keyboard shortcuts for panels: Ctrl+1..7 toggle, customizable, conflict detection.

use crate::domain::workspace::PanelId;
use crate::ui::panel_manager::PanelManager;
use cpui::{Key, Modifiers, Ui};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelShortcut {
    pub panel: PanelId,
    pub key: Key,
    pub modifiers: Modifiers,
}

impl PanelShortcut {
    pub fn ctrl_digit(panel: PanelId, digit: usize) -> Self {
        Self {
            panel,
            key: match digit {
                1 => Key::Num1,
                2 => Key::Num2,
                3 => Key::Num3,
                4 => Key::Num4,
                5 => Key::Num5,
                6 => Key::Num6,
                7 => Key::Num7,
                _ => Key::Num1,
            },
            modifiers: Modifiers::CTRL,
        }
    }
}

pub struct PanelShortcutRegistry {
    pub shortcuts: BTreeMap<PanelId, PanelShortcut>,
}

impl Default for PanelShortcutRegistry {
    fn default() -> Self {
        let panels = [
            PanelId::Thumbnails,
            PanelId::Layers,
            PanelId::ToolChest,
            PanelId::Properties,
            PanelId::MarkupsList,
            PanelId::Quantities,
        ];
        let mut shortcuts = BTreeMap::new();
        for (i, p) in panels.iter().enumerate() {
            shortcuts.insert(p.clone(), PanelShortcut::ctrl_digit(p.clone(), i + 1));
        }
        // Stamps is not in PanelId enum; skip (domain gap).
        Self { shortcuts }
    }
}

impl PanelShortcutRegistry {
    /// Detect conflicts: returns list of panels sharing the same (key, modifiers).
    pub fn conflicts(&self) -> Vec<(PanelId, PanelId)> {
        let mut out = Vec::new();
        let entries: Vec<_> = self.shortcuts.iter().collect();
        for i in 0..entries.len() {
            for j in (i + 1)..entries.len() {
                if entries[i].1.key == entries[j].1.key
                    && entries[i].1.modifiers == entries[j].1.modifiers
                {
                    out.push((entries[i].0.clone(), entries[j].0.clone()));
                }
            }
        }
        out
    }

    /// Handle keyboard input this frame. Toggles panel on matching shortcut.
    pub fn handle(&self, ui: &mut Ui, manager: &mut PanelManager) {
        for (panel, sc) in &self.shortcuts {
            // TODO: use cpui input API to check key presses
            // if ui.input(|input| input.key_pressed(sc.key) && input.modifiers == sc.modifiers) {
            //     // toggle behavior: hidden->show, visible->focus, focused->hide
            //     if manager.is_visible(panel.clone()) {
            //         if manager.focused_panel.as_ref() == Some(panel) {
            //             manager.toggle_panel(panel.clone());
            //             manager.focused_panel = None;
            //         } else {
            //             manager.focused_panel = Some(panel.clone());
            //         }
            //     } else {
            //         manager.toggle_panel(panel.clone());
            //         manager.focused_panel = Some(panel.clone());
            //     }
            // }
        }
    }
}
