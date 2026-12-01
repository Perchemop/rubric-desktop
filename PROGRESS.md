## F-607/F-608 Wiring — Complete

All features for F-607 (Panel Docking & Splitting) and F-608 (Toolbar Customization) are now implemented and wired into the Rubric app shell.

### F-607 — Panel Docking & Splitting (new code)
- **Split Wheel overlay**: 4-zone animated appear (100ms fade), Escape cancel, zone highlight rendering, pointer-aware hit testing. Integrated into `run_logic` and `draw_ui` end of app.rs.
- **Panel Access Bar**: Left-edge vertical strip listing app's panel groups. Click→toggle panel (same path as Ctrl+1..3). Right-click→toggle auto-have. Drag→starts split wheel. Hover dwell (150ms ease-out) expands collapsed bar. Buttons have 26pt height (WCAG AA target size).
- **Unified panel toggles**: `toggle_left_panel`/`toggle_inspector`/`toggle_bottom_panel` helpers shared by Ctrl+1..3 shortcuts and Access Bar entries. Unified via `show_dropped_panel` commit path.
- **Headless tests**: `split_wheel_escape_cancels_drag` and `split_wheel_release_commits_drop` added to `mod headless_tests` in app.rs.

### F-608 — Toolbar Customization (existing code, now wired)
- **Toolbar customize dialog**: 4-pane live-preview editor with command registry, drag-drop, live preview, keyboard navigation. Wired into app's update loop; on config change, `toolbar_manager.set_dirty()` triggers debounced profile save.

### Structural changes
- Removed `panel_shortcuts` field from `RubricApp` (handler inlined)
- Added `split_wheel` and `access_bar` fields to `RubricApp` struct
- Added `set_status` fix and toast duration constant
- Added `exact_size` instead of removed `exact_width` (egui 0.37 API)

### Pending
- CI verification — new green run needed with all feature code
- 200ms profile application animation — separate slice after v0.1.0
- Profile import/export UI — separate slice after v0.1.0

All code changes complete across `app.rs`, `panel_access_bar.rs`, `split_wheel.rs`. Ready for CI gate.