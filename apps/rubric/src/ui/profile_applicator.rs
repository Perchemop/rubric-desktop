//! Apply a profile to the application UI state.

use crate::domain::profile::Profile;
use crate::ui::app::RubricApp;

impl RubricApp {
    /// Apply a complete profile to the application state.
    pub fn apply_profile(&mut self, ctx: &egui::Context, profile: &Profile) -> anyhow::Result<()> {
        // Apply panel layout
        self.panel_manager
            .apply_layout(profile.panel_layout.clone());

        // Apply toolbar layout
        self.apply_toolbar_layout(&profile.toolbar_layout);

        // Apply measurement defaults
        self.ui.unit = profile.measurement_defaults.unit;
        self.history.current_mut().settings.precision = profile.measurement_defaults.precision;
        if let Some(scale) = profile.measurement_defaults.scale {
            if let Some(page) = self.active_doc_mut().and_then(|doc| doc.pages.first_mut()) {
                page.scale = scale;
            }
        }
        self.ui.grid = profile.measurement_defaults.grid;
        // rulers_visible is tracked via grid.snap

        // Apply canvas settings. Issue #470: go through the canvas-centre
        // anchored setter so a profile's zoom scales the page about the middle
        // of the view instead of its top-left corner. Headless (no canvas rect
        // yet) it is a plain clamped zoom change, so the value still lands.
        self.zoom_around_canvas_centre(profile.canvas_settings.zoom);
        // ruler_visible and guides_visible are tracked via grid.snap
        // background_color would need a canvas_background field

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

        // Main toolbar. v0.8.13 P2: the Quick Access Area was merged into Main,
        // so a profile's quick-access commands are folded into the Main row
        // (prepended, deduplicated) instead of rebuilding a separate toolbar.
        // Predefined profiles keep `save` only in their quick_access list, so
        // without this merge the Save command would vanish on profile apply.
        if toolbar_layout.visible {
            let mut items: Vec<crate::ui::toolbar_runtime::ToolbarItem> = Vec::new();
            if let Some(qa) = &toolbar_layout.quick_access {
                for id in &qa.commands {
                    let item = crate::ui::toolbar_runtime::ToolbarItem::Tool(id.clone());
                    if !items.contains(&item) {
                        items.push(item);
                    }
                }
            }
            for id in &toolbar_layout.tool_order {
                let item = crate::ui::toolbar_runtime::ToolbarItem::from_flat_id(id);
                if !items.contains(&item) {
                    items.push(item);
                }
            }
            let main_toolbar = crate::ui::toolbar_runtime::ToolbarConfig {
                id: "main".to_string(),
                name: "Main Toolbar".to_string(),
                predefined: true,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                visible: true,
                items,
                locked_override: toolbar_layout.lock_overrides.get("main").copied(),
            };
            self.toolbar_manager.toolbars.push(main_toolbar);
        }

        // Properties Toolbar - restore from profile if available
        let (properties_visible, properties_items) =
            if let Some(pt) = &toolbar_layout.properties_toolbar {
                let items = pt
                    .items
                    .iter()
                    .map(|id| crate::ui::toolbar_runtime::ToolbarItem::Tool(id.clone()))
                    .collect();
                (pt.visible, items)
            } else {
                (true, Vec::new())
            };
        let properties = crate::ui::toolbar_runtime::ToolbarConfig {
            id: "properties".to_string(),
            name: "Properties Toolbar".to_string(),
            predefined: true,
            dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
            visible: properties_visible,
            items: properties_items,
            locked_override: toolbar_layout.lock_overrides.get("properties").copied(),
        };
        self.toolbar_manager.toolbars.push(properties);

        // Custom toolbars
        for (id, custom) in &toolbar_layout.custom_toolbars {
            let tb = crate::ui::toolbar_runtime::ToolbarConfig {
                id: id.clone(),
                name: custom.name.clone(),
                predefined: false,
                dock: crate::ui::toolbar_runtime::ToolbarDock::Top,
                visible: custom.visible,
                items: custom
                    .tools
                    .iter()
                    .map(|cmd_id| crate::ui::toolbar_runtime::ToolbarItem::from_flat_id(cmd_id))
                    .collect(),
                locked_override: toolbar_layout.lock_overrides.get(id).copied(),
            };
            self.toolbar_manager.toolbars.push(tb);
        }

        // Restore global lock state and custom overrides. The map is
        // replaced wholesale so overrides from a previous profile do not
        // linger (AC-30).
        self.toolbar_manager.lock.global_locked = toolbar_layout.locked;
        self.toolbar_manager.lock.custom_overrides.clear();
        for (id, locked) in &toolbar_layout.lock_overrides {
            self.toolbar_manager
                .lock
                .custom_overrides
                .insert(id.clone(), *locked);
        }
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
