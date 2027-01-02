//! Toolbar runtime: builds egui toolbars from a [`ToolbarConfig`] and renders
//! the Main Toolbar, Properties Toolbar and custom toolbars.
//!
//! v0.8.13 P2 (shell subtraction) merged the Quick Access Area into the Main
//! Toolbar: the two duplicated each other, so Main now carries the one command
//! Quick Access uniquely held (`save`) and the separate Quick Access toolbar is
//! gone. Command buttons gained real hover/active/disabled states, and the Main
//! row is wrapped in a horizontal `ScrollArea` so a narrow window scrolls the
//! toolbar instead of clipping it.
//!
//! Domain persistence (profile integration) is a hook only at this stage: the
//! runtime calls `on_change`-style callbacks via the `ToolbarManager::dirty`
//! flag so the app shell can debounce-save to the profile.

use eframe::egui::{self, Ui};

use crate::domain::project::Tool;

/// A single entry in a toolbar.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ToolbarItem {
    /// A command from the command registry, identified by its string id.
    Tool(String),
    /// A visual separator.
    Divider,
    /// Flexible spacer.
    Spacer,
}

impl ToolbarItem {
    /// Build a runtime item from a flat persisted id, honouring the reserved
    /// divider/spacer markers so structural items survive a profile round-trip.
    pub fn from_flat_id(id: &str) -> Self {
        match id {
            crate::domain::toolbar::DIVIDER_MARKER => ToolbarItem::Divider,
            crate::domain::toolbar::SPACER_MARKER => ToolbarItem::Spacer,
            other => ToolbarItem::Tool(other.to_string()),
        }
    }
}

/// Visibility + lock state for one toolbar.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ToolbarConfig {
    /// Stable id (e.g. "main", "properties", or a custom name).
    pub id: String,
    /// Display name shown in the customization dialog.
    pub name: String,
    /// Whether this toolbar is predefined (not deletable/renamable).
    pub predefined: bool,
    /// Docking edge for custom toolbars.
    pub dock: ToolbarDock,
    /// Whether the toolbar is currently visible.
    pub visible: bool,
    /// Ordered items.
    pub items: Vec<ToolbarItem>,
    /// Per-toolbar lock override (only meaningful for custom toolbars).
    pub locked_override: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum ToolbarDock {
    #[default]
    Top,
    Left,
    Right,
    Bottom,
    Float,
}

/// Live UI state the toolbar needs to paint real button states (v0.8.13 P2).
///
/// Passed by the shell each frame so a command button can show the active tool
/// (selected), and disable a command that cannot act yet (Save with no unsaved
/// changes, Paste with an empty style clipboard). UI-only; never persisted.
#[derive(Debug, Clone, Copy, Default)]
pub struct ToolbarState {
    /// The currently active drawing tool, for the selected button state.
    pub active_tool: Option<Tool>,
    /// Whether the project has unsaved changes (gates the Save button).
    pub dirty: bool,
    /// Whether a markup style is on the clipboard (gates Paste Properties).
    pub has_style_clipboard: bool,
}

/// Runtime manager owning toolbar configs + lock state. Builds egui UI.
#[derive(Debug, Clone, Default)]
pub struct ToolbarManager {
    pub toolbars: Vec<ToolbarConfig>,
    pub lock: crate::domain::toolbar::ToolbarLockState,
    /// Set when config changed; app shell debounces save (500ms).
    pub dirty: bool,
    /// Last change instant for debounce.
    pub last_change: Option<std::time::Instant>,
}

impl ToolbarManager {
    pub fn new() -> Self {
        let mut manager = Self::default();
        // Initialize the predefined toolbars with sensible defaults so the app
        // is usable before any profile is loaded (F-608 AC-05). v0.8.13 P2:
        // Quick Access was merged into Main (its `save` command is prepended;
        // every other Quick Access entry duplicated Main), so Main is the only
        // command toolbar besides Properties.
        let tool = |id: &str| ToolbarItem::Tool(id.to_string());
        manager.toolbars.push(ToolbarConfig {
            id: "main".to_string(),
            name: "Main Toolbar".to_string(),
            predefined: true,
            dock: ToolbarDock::Top,
            visible: true,
            items: vec![
                tool("save"),
                tool("sel"),
                tool("pan"),
                ToolbarItem::Divider,
                tool("zi"),
                tool("zo"),
                tool("zf"),
                ToolbarItem::Divider,
                tool("hl"),
                tool("txt"),
                tool("rect"),
                tool("ink"),
                tool("stamp"),
                ToolbarItem::Divider,
                tool("ln"),
                tool("ar"),
                tool("cal"),
                ToolbarItem::Divider,
                tool("add_cm"),
                tool("status"),
            ],
            locked_override: None,
        });
        manager.toolbars.push(ToolbarConfig {
            id: "properties".to_string(),
            name: "Properties Toolbar".to_string(),
            predefined: true,
            dock: ToolbarDock::Top,
            visible: true,
            items: vec![
                tool("copy_prop"),
                tool("paste_prop"),
                tool("toggle_lock"),
                tool("layer"),
            ],
            locked_override: None,
        });
        manager
    }

    /// Friendly display name for a command id (falls back to the raw id).
    fn command_label(id: &str) -> String {
        crate::domain::commands::get_command(id)
            .map(|c| c.name)
            .unwrap_or_else(|| id.to_string())
    }

    /// Hover tooltip for a command id: the registry description when present.
    fn command_tooltip(id: &str) -> String {
        crate::domain::commands::get_command(id)
            .map(|c| c.description)
            .unwrap_or_default()
    }

    /// Whether a command id selects a drawing tool, and which one. Mirrors the
    /// tool arms of `RubricApp::execute_toolbar_command` so a toolbar button can
    /// paint the active-tool selected state without the runtime knowing the app.
    fn tool_for_command_id(id: &str) -> Option<Tool> {
        Some(match id {
            "sel" => Tool::Select,
            "hl" => Tool::Highlight,
            "sk" => Tool::Strikeout,
            "ul" => Tool::Underline,
            "sq" => Tool::Squiggly,
            "txt" => Tool::Text,
            "co" => Tool::Callout,
            "note" => Tool::Note,
            "stamp" => Tool::Stamp,
            "legend" => Tool::Legend,
            "rect" => Tool::Rectangle,
            "ell" => Tool::Ellipse,
            "cld" => Tool::Cloud,
            "poly" => Tool::Polygon,
            "pline" => Tool::Polyline,
            "line" => Tool::Line,
            "arrow" => Tool::Arrow,
            "ink" => Tool::Ink,
            "ln" => Tool::MeasureLength,
            "perim" => Tool::MeasurePerimeter,
            "ar" => Tool::MeasureArea,
            "ang" => Tool::MeasureAngle,
            "dia" => Tool::MeasureDiameter,
            "rad" => Tool::MeasureRadius,
            "cnt" => Tool::MeasureCount,
            "cal" => Tool::Calibrate,
            _ => return None,
        })
    }

    /// Whether a command button is disabled in the current state (v0.8.13 P2).
    /// Only the two commands whose preconditions are observable here have a
    /// real disabled state: Save (nothing unsaved) and Paste Properties (empty
    /// clipboard). Everything else is always actionable.
    fn command_disabled(id: &str, state: &ToolbarState) -> bool {
        match id {
            "save" => !state.dirty,
            "paste_prop" => !state.has_style_clipboard,
            _ => false,
        }
    }

    /// Render one toolbar's items as a horizontal row of command buttons with
    /// real hover/active/disabled states (v0.8.13 P2). Shared by the Main,
    /// Properties and custom toolbars so every command button behaves the same.
    /// Writes the clicked command id into `active_command` and returns whether
    /// any command fired. `Button` registers its own accessible label, so no
    /// manual `widget_info` is needed here.
    fn render_toolbar_items(
        ui: &mut Ui,
        items: &[ToolbarItem],
        state: &ToolbarState,
        active_command: &mut Option<String>,
    ) -> bool {
        let mut clicked = false;
        for item in items {
            match item {
                ToolbarItem::Tool(id) => {
                    let label = Self::command_label(id);
                    let selected = match Self::tool_for_command_id(id) {
                        Some(tool) => state.active_tool == Some(tool),
                        None => false,
                    };
                    let enabled = !Self::command_disabled(id, state);
                    let tooltip = Self::command_tooltip(id);
                    let resp = ui.add_enabled(enabled, egui::Button::new(label).selected(selected));
                    // egui 0.38: `on_hover_text` consumes the Response, so read
                    // the click first, then attach the tooltip.
                    let was_clicked = resp.clicked();
                    // AccessKit: the button's visible text (and tooltip below)
                    // serve as the accessible name; egui registers them
                    // automatically, so no explicit widget_info is needed.
                    if !tooltip.is_empty() {
                        resp.on_hover_text(tooltip);
                    }
                    if was_clicked {
                        *active_command = Some(id.clone());
                        clicked = true;
                    }
                }
                ToolbarItem::Divider => {
                    ui.separator();
                }
                ToolbarItem::Spacer => {
                    ui.add_space(8.0);
                }
            }
        }
        clicked
    }

    pub fn is_locked(&self, toolbar_id: &str) -> bool {
        // Custom override takes precedence over global lock:
        // override=true -> always locked; override=false -> always unlocked.
        if let Some(ov) = self.lock.custom_overrides.get(toolbar_id) {
            return *ov;
        }
        self.lock.global_locked
    }

    pub fn set_dirty(&mut self) {
        self.dirty = true;
        self.last_change = Some(std::time::Instant::now());
    }

    /// Debounced persistence hook: returns true when 500ms elapsed since last change.
    pub fn should_persist(&self) -> bool {
        if !self.dirty {
            return false;
        }
        self.last_change
            .map(|t| t.elapsed().as_millis() >= 500)
            .unwrap_or(false)
    }

    pub fn mark_persisted(&mut self) {
        self.dirty = false;
    }

    /// Render the main toolbar (top, horizontal). Returns true if a command was
    /// clicked. v0.8.13 P2: wrapped in a horizontal `ScrollArea` so a narrow
    /// window scrolls the toolbar instead of clipping it.
    pub fn render_main_toolbar(
        &self,
        ui: &mut Ui,
        state: &ToolbarState,
        active_command: &mut Option<String>,
    ) -> bool {
        let cfg = self.toolbars.iter().find(|t| t.id == "main");
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        // Lock state affects customization (dialog), not command execution.
        // The default auto_shrink gives a horizontal toolbar width
        // min(available, content): it fills the row when the buttons fit and
        // scrolls when they do not, so nothing is ever clipped.
        let mut clicked = false;
        let output = egui::ScrollArea::horizontal()
            .id_salt("main_toolbar_scroll")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    clicked = Self::render_toolbar_items(ui, &cfg.items, state, active_command);
                });
            });
        // Issue #474: when the row overflows, the v0.8.14 chevron was a
        // decorative 8px notch that read as a stray glyph and did nothing.
        // Replace it with a real "More..." overflow menu that lists every
        // toolbar command, so a clipped command stays reachable. The
        // ScrollArea above still scrolls the row itself.
        let has_overflow = output.inner_rect.width() < output.content_size.x;
        if has_overflow {
            let mut overflow_clicked = false;
            ui.menu_button("More...", |ui| {
                for item in &cfg.items {
                    if let ToolbarItem::Tool(id) = item {
                        let label = Self::command_label(id);
                        let enabled = !Self::command_disabled(id, state);
                        let tooltip = Self::command_tooltip(id);
                        let resp = ui.add_enabled(enabled, egui::Button::new(label));
                        let was_clicked = resp.clicked();
                        if !tooltip.is_empty() {
                            resp.on_hover_text(tooltip);
                        }
                        if was_clicked {
                            *active_command = Some(id.clone());
                            overflow_clicked = true;
                            ui.close();
                        }
                    }
                }
            });
            if overflow_clicked {
                clicked = true;
            }
        }
        clicked
    }

    /// Render properties toolbar (below main, auto-show/hide controlled by caller).
    /// Returns true if a command was clicked.
    pub fn render_properties_toolbar(
        &self,
        ui: &mut Ui,
        state: &ToolbarState,
        active_command: &mut Option<String>,
    ) -> bool {
        let mut clicked = false;
        let cfg = self.toolbars.iter().find(|t| t.id == "properties");
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        ui.horizontal(|ui| {
            clicked = Self::render_toolbar_items(ui, &cfg.items, state, active_command);
        });
        clicked
    }

    /// Render custom toolbars (dockable). Caller positions them.
    pub fn render_custom_toolbar(
        &self,
        ui: &mut Ui,
        id: &str,
        state: &ToolbarState,
        active_command: &mut Option<String>,
    ) -> bool {
        let mut clicked = false;
        let cfg = self.toolbars.iter().find(|t| t.id == id);
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        // Lock state affects customization (dialog), not command execution.
        ui.horizontal(|ui| {
            clicked = Self::render_toolbar_items(ui, &cfg.items, state, active_command);
        });
        clicked
    }

    /// Convert current toolbar state to a ToolbarProfileConfig for profile persistence.
    pub fn to_profile_config(&self) -> crate::domain::toolbar::ToolbarProfileConfig {
        let domain_toolbar = |tb: &ToolbarConfig| crate::domain::toolbar::ToolbarConfig {
            id: tb.id.clone(),
            name: tb.name.clone(),
            predefined: tb.predefined,
            visible: tb.visible,
            items: tb
                .items
                .iter()
                .map(|i| match i {
                    ToolbarItem::Tool(id) => crate::domain::toolbar::ToolbarItem::tool(id.clone()),
                    ToolbarItem::Divider => crate::domain::toolbar::ToolbarItem::Divider,
                    ToolbarItem::Spacer => crate::domain::toolbar::ToolbarItem::Spacer,
                })
                .collect(),
            lock_state: tb.locked_override,
        };

        let main_toolbar = self
            .toolbars
            .iter()
            .find(|t| t.id == "main")
            .map(domain_toolbar)
            .unwrap_or_else(crate::domain::toolbar::ToolbarConfig::main);

        // v0.8.13 P2: Quick Access was merged into Main, so no commands are
        // persisted here. The field stays in the schema (an empty config) so
        // profiles written by earlier versions still load unchanged.
        let quick_access = crate::domain::toolbar::QuickAccessConfig::new(Vec::new());

        let properties_toolbar = self
            .toolbars
            .iter()
            .find(|t| t.id == "properties")
            .map(domain_toolbar)
            .unwrap_or_else(crate::domain::toolbar::ToolbarConfig::properties);

        let custom_toolbars: Vec<crate::domain::toolbar::ToolbarConfig> = self
            .toolbars
            .iter()
            .filter(|tb| !tb.predefined)
            .map(domain_toolbar)
            .collect();

        crate::domain::toolbar::ToolbarProfileConfig {
            main_toolbar,
            quick_access,
            properties_toolbar,
            custom_toolbars,
            lock_state: self.lock.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F-608 AC-05 / v0.8.13 P2: the predefined toolbars exist with usable
    /// defaults on first run. Quick Access is gone (merged into Main), so only
    /// Main and Properties remain.
    #[test]
    fn new_initializes_predefined_toolbars_without_quick_access() {
        let mgr = ToolbarManager::new();
        for id in ["main", "properties"] {
            let tb = mgr
                .toolbars
                .iter()
                .find(|t| t.id == id)
                .unwrap_or_else(|| panic!("toolbar '{}' missing on first run", id));
            assert!(tb.predefined, "toolbar '{}' must be predefined", id);
            assert!(tb.visible, "toolbar '{}' must be visible by default", id);
            assert!(
                !tb.items.is_empty(),
                "toolbar '{}' must ship with default items",
                id
            );
        }
        assert!(
            mgr.toolbars.iter().all(|t| t.id != "quick_access"),
            "quick access toolbar must be gone after the v0.8.13 P2 merge"
        );
    }

    /// v0.8.13 P2: the Quick Access `save` command was merged into Main, so
    /// Main leads with Save and still carries every tool it shipped before.
    #[test]
    fn main_toolbar_absorbs_quick_access_save() {
        let mgr = ToolbarManager::new();
        let main = mgr.toolbars.iter().find(|t| t.id == "main").unwrap();
        assert_eq!(
            main.items.first(),
            Some(&ToolbarItem::Tool("save".to_string())),
            "Main must lead with the merged Save command"
        );
        for id in ["sel", "hl", "rect", "ink", "cal", "add_cm", "status"] {
            assert!(
                main.items.contains(&ToolbarItem::Tool(id.to_string())),
                "Main must keep its former tool '{}' after the merge",
                id
            );
        }
    }

    /// Every default item id must resolve in the domain command registry, so
    /// no dead buttons ship.
    #[test]
    fn default_item_ids_exist_in_registry() {
        let mgr = ToolbarManager::new();
        for tb in &mgr.toolbars {
            for item in &tb.items {
                if let ToolbarItem::Tool(id) = item {
                    assert!(
                        crate::domain::commands::has_command(id),
                        "toolbar '{}' ships unknown command '{}'",
                        tb.id,
                        id
                    );
                }
            }
        }
    }

    /// v0.8.13 P2: F-608 AC-29/30 round-trip. Main items survive; Quick Access
    /// is now always empty in the persisted config (merged into Main).
    #[test]
    fn to_profile_config_preserves_default_items() {
        let mgr = ToolbarManager::new();
        let cfg = mgr.to_profile_config();
        let mgr_main = mgr.toolbars.iter().find(|t| t.id == "main").unwrap();
        assert_eq!(
            cfg.main_toolbar.items.len(),
            mgr_main.items.len(),
            "main items survive roundtrip"
        );
        assert!(
            cfg.quick_access.commands.is_empty(),
            "quick access is empty after the merge"
        );
        let mgr_props = mgr.toolbars.iter().find(|t| t.id == "properties").unwrap();
        assert_eq!(
            cfg.properties_toolbar.items.len(),
            mgr_props.items.len(),
            "properties items survive roundtrip"
        );
    }

    /// v0.8.13 P2: command button state mapping. The active tool selects its
    /// button; Save disables when not dirty; Paste Properties disables when the
    /// style clipboard is empty.
    #[test]
    fn command_button_states_reflect_live_state() {
        assert_eq!(
            ToolbarManager::tool_for_command_id("sel"),
            Some(Tool::Select)
        );
        assert_eq!(ToolbarManager::tool_for_command_id("save"), None);
        assert_eq!(ToolbarManager::tool_for_command_id("zi"), None);

        // Save is disabled unless the project is dirty.
        let clean = ToolbarState::default();
        assert!(ToolbarManager::command_disabled("save", &clean));
        let dirty = ToolbarState {
            dirty: true,
            ..Default::default()
        };
        assert!(!ToolbarManager::command_disabled("save", &dirty));

        // Paste Properties is disabled unless a style is on the clipboard.
        assert!(ToolbarManager::command_disabled("paste_prop", &clean));
        let copied = ToolbarState {
            has_style_clipboard: true,
            ..Default::default()
        };
        assert!(!ToolbarManager::command_disabled("paste_prop", &copied));
    }

    /// Lock semantics: global lock locks predefined toolbars; a custom
    /// override can unlock one.
    #[test]
    fn lock_state_respects_overrides() {
        let mut mgr = ToolbarManager::new();
        mgr.lock.global_locked = true;
        assert!(mgr.is_locked("main"));
        assert!(mgr.is_locked("custom_a"));
        mgr.lock
            .custom_overrides
            .insert("custom_a".to_string(), false);
        assert!(
            !mgr.is_locked("custom_a"),
            "override unlocks custom toolbar"
        );
        assert!(mgr.is_locked("main"), "predefined stays locked");
    }
}
