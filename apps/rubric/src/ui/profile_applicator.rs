//! Apply a profile to the application UI state.

use crate::domain::profile::Profile;
use crate::ui::app::RubricApp;

impl RubricApp {
    /// Apply a complete profile to the application state.
    pub fn apply_profile(&mut self, ctx: &egui::Context, profile: &Profile) -> anyhow::Result<()> {
        // Apply panel layout
        self.panel_manager.apply_layout(profile.panel_layout.clone());

        // Apply toolbar layout
        self.apply_toolbar_layout(&profile.toolbar_layout);

        // Apply measurement defaults
        self.measurement_unit = profile.measurement_defaults.unit;
        self.measurement_precision = profile.measurement_defaults.precision;
        if let Some(scale) = profile.measurement_defaults.scale {
            self.measurement_scale = Some(scale);
        }
        self.grid = profile.measurement_defaults.grid;
        self.rulers_visible = profile.measurement_defaults.rulers_visible;

        // Apply canvas settings
        self.canvas_zoom = profile.canvas_settings.zoom;
        self.ruler_visible = profile.canvas_settings.ruler_visible;
        self.guides_visible = profile.canvas_settings.guides_visible;
        if let Some(bg) = profile.canvas_settings.background_color {
            self.canvas_background = Some(bg);
        }

        // Apply theme override
        if let Some(theme) = profile.theme_override {
            self.set_theme(ctx, theme);
        }

        // Update active profile name
        self.active_profile = profile.name.clone();

        Ok(())
    }

    fn apply_toolbar_layout(&mut self, toolbar_layout: &crate::domain::profile::ToolbarLayout) {
        // Apply toolbar visibility and tool order
        self.toolbar_manager.toolbars.clear();
        
        // Main toolbar
        if toolbar_layout.visible {
            let mut main_toolbar = crate::ui::toolbar_runtime::ToolbarConfig {
                id: "main".to_string(),
                name: "Main Toolbar".to_string(),
                predefined: true,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                visible: true,
                items: toolbar_layout.tool_order.iter()
                    .map(|id| crate::ui::toolbar_runtime::ToolbarItem::Tool(crate::domain::toolbar::CommandId::new(id.clone())))
                    .collect(),
                locked_override: None,
            };
            self.toolbar_manager.toolbars.push(main_toolbar);
        }

        // Quick Access Area
        let mut quick_access = crate::ui::toolbar_runtime::ToolbarConfig {
            id: "quick_access".to_string(),
            name: "Quick Access Area".to_string(),
            predefined: true,
            dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
            visible: true,
            items: Vec::new(),
            locked_override: None,
        };
        self.toolbar_manager.toolbars.push(quick_access);

        // Properties Toolbar
        let mut properties = crate::ui::toolbar_runtime::ToolbarConfig {
            id: "properties".to_string(),
            name: "Properties Toolbar".to_string(),
            predefined: true,
            dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
            visible: true,
            items: Vec::new(),
            locked_override: None,
        };
        self.toolbar_manager.toolbars.push(properties);

        // Custom toolbars
        for (id, custom) in &toolbar_layout.custom_toolbars {
            let mut tb = crate::ui::toolbar_runtime::ToolbarConfig {
                id: id.clone(),
                name: custom.name.clone(),
                predefined: false,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                visible: custom.visible,
                items: custom.tools.iter()
                    .map(|cmd_id| crate::ui::toolbar_runtime::ToolbarItem::Tool(crate::domain::toolbar::CommandId::new(cmd_id.clone())))
                    .collect(),
                locked_override: None,
            };
            self.toolbar_manager.toolbars.push(tb);
        }

        self.toolbar_manager.lock.global_locked = toolbar_layout.locked;
        self.toolbar_manager.set_dirty();
    }
}

/// Helper to get the active profile name from settings.
pub fn get_active_profile_name(app: &RubricApp) -> String {
    app.active_profile.clone()
}

/// Helper to set the active profile name in settings.
pub fn set_active_profile_name(app: &mut RubricApp, name: String) {
    app.active_profile = name;
}
