//! Toolbar runtime: builds egui toolbars from a [`ToolbarConfig`] and renders
//! the Main Toolbar, Quick Access Area, Properties Toolbar and custom toolbars.
//!
//! Domain persistence (profile integration) is a hook only at this stage: the
//! runtime calls `on_change`-style callbacks via the `ToolbarManager::dirty`
//! flag so the app shell can debounce-save to the profile.

use eframe::egui::Ui;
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
    /// Stable id (e.g. "main", "quick_access", "properties", or custom name).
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
        // Initialize the three predefined toolbars with sensible defaults so
        // the app is usable before any profile is loaded (F-608 AC-05).
        let tool = |id: &str| ToolbarItem::Tool(id.to_string());
        manager
            .toolbars
            .push(crate::ui::toolbar_runtime::ToolbarConfig {
                id: "main".to_string(),
                name: "Main Toolbar".to_string(),
                predefined: true,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                visible: true,
                items: vec![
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
        manager
            .toolbars
            .push(crate::ui::toolbar_runtime::ToolbarConfig {
                id: "quick_access".to_string(),
                name: "Quick Access Area".to_string(),
                predefined: true,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                visible: true,
                items: vec![
                    tool("save"),
                    tool("zi"),
                    tool("zo"),
                    tool("zf"),
                    tool("sel"),
                    tool("hl"),
                    tool("ln"),
                    tool("add_cm"),
                ],
                locked_override: None,
            });
        manager
            .toolbars
            .push(crate::ui::toolbar_runtime::ToolbarConfig {
                id: "properties".to_string(),
                name: "Properties Toolbar".to_string(),
                predefined: true,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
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

    pub fn is_locked(&self, toolbar_id: &str) -> bool {
        // Custom override takes precedence over global lock:
        // override=true → always locked; override=false → always unlocked.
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

    /// Render the main toolbar (top, horizontal). Returns true if a command was clicked.
    pub fn render_main_toolbar(&self, ui: &mut Ui, _active_command: &mut Option<String>) -> bool {
        let mut clicked = false;
        let cfg = self.toolbars.iter().find(|t| t.id == "main");
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        // Lock state affects customization (dialog), not command execution.
        ui.horizontal(|ui| {
            for item in &cfg.items {
                match item {
                    ToolbarItem::Tool(id) => {
                        let label = Self::command_label(id);
                        if ui.button(label).clicked() {
                            *_active_command = Some(id.clone());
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
        });
        clicked
    }

    /// Render the quick access area (top-right, flexible).
    pub fn render_quick_access(&self, ui: &mut Ui, _active_command: &mut Option<String>) -> bool {
        let mut clicked = false;
        let cfg = self.toolbars.iter().find(|t| t.id == "quick_access");
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        ui.horizontal(|ui| {
            for item in &cfg.items {
                match item {
                    ToolbarItem::Tool(id) => {
                        let label = Self::command_label(id);
                        if ui.small_button(label).clicked() {
                            *_active_command = Some(id.clone());
                            clicked = true;
                        }
                    }
                    ToolbarItem::Divider => {
                        ui.separator();
                    }
                    ToolbarItem::Spacer => {
                        ui.add_space(4.0);
                    }
                }
            }
        });
        clicked
    }

    /// Render properties toolbar (below main, auto-show/hide controlled by caller).
    /// Returns true if a command was clicked.
    pub fn render_properties_toolbar(
        &self,
        ui: &mut Ui,
        _active_command: &mut Option<String>,
    ) -> bool {
        let mut clicked = false;
        let cfg = self.toolbars.iter().find(|t| t.id == "properties");
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        ui.horizontal(|ui| {
            for item in &cfg.items {
                match item {
                    ToolbarItem::Tool(id) => {
                        let label = Self::command_label(id);
                        if ui.small_button(label).clicked() {
                            *_active_command = Some(id.clone());
                            clicked = true;
                        }
                    }
                    ToolbarItem::Divider => {
                        ui.separator();
                    }
                    ToolbarItem::Spacer => {
                        ui.add_space(4.0);
                    }
                }
            }
        });
        clicked
    }

    /// Render custom toolbars (dockable). Caller positions them.
    pub fn render_custom_toolbar(
        &self,
        ui: &mut Ui,
        id: &str,
        _active_command: &mut Option<String>,
    ) -> bool {
        let mut clicked = false;
        let cfg = self.toolbars.iter().find(|t| t.id == id);
        let Some(cfg) = cfg else { return false };
        if !cfg.visible {
            return false;
        }
        // Lock state affects customization (dialog), not command execution.
        ui.horizontal(|ui| {
            for item in &cfg.items {
                match item {
                    ToolbarItem::Tool(cmd) => {
                        let label = Self::command_label(cmd);
                        if ui.button(label).clicked() {
                            *_active_command = Some(cmd.clone());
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

        let quick_access_items: Vec<crate::domain::toolbar::CommandId> = self
            .toolbars
            .iter()
            .find(|t| t.id == "quick_access")
            .map(|tb| {
                tb.items
                    .iter()
                    .filter_map(|i| match i {
                        ToolbarItem::Tool(id) => {
                            Some(crate::domain::toolbar::CommandId::new(id.clone()))
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();

        let quick_access = crate::domain::toolbar::QuickAccessConfig::new(quick_access_items);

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

    /// F-608 AC-05: the three predefined toolbars exist with usable defaults
    /// on first run (no empty toolbars).
    #[test]
    fn new_initializes_three_predefined_toolbars_with_items() {
        let mgr = ToolbarManager::new();
        for id in ["main", "quick_access", "properties"] {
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

    /// Quick Access default stays within the spec bounds (5-12 tools).
    #[test]
    fn default_quick_access_within_spec_bounds() {
        let mgr = ToolbarManager::new();
        let qa = mgr
            .toolbars
            .iter()
            .find(|t| t.id == "quick_access")
            .unwrap();
        let tools = qa
            .items
            .iter()
            .filter(|i| matches!(i, ToolbarItem::Tool(_)))
            .count();
        assert!(
            (5..=12).contains(&tools),
            "quick access has {} tools (spec: 5-12)",
            tools
        );
    }

    /// F-608 AC-29/30: default config round-trips through the profile config
    /// without losing items.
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
        let mgr_qa = mgr
            .toolbars
            .iter()
            .find(|t| t.id == "quick_access")
            .unwrap();
        assert_eq!(
            cfg.quick_access.commands.len(),
            mgr_qa
                .items
                .iter()
                .filter(|i| matches!(i, ToolbarItem::Tool(_)))
                .count(),
            "quick access commands survive roundtrip"
        );
        let mgr_props = mgr.toolbars.iter().find(|t| t.id == "properties").unwrap();
        assert_eq!(
            cfg.properties_toolbar.items.len(),
            mgr_props.items.len(),
            "properties items survive roundtrip"
        );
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
