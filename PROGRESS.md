## F-607/F-608 Wiring — Complete (CI green, PR #277 merged)

All features for F-607 (Panel Docking & Splitting) and F-608 (Toolbar Customization) are now implemented, wired, CI-verified, and merged to `main` via PR #277 (commit 56cc495).

### F-607 — Panel Docking & Splitting (new code)
- **Split Wheel overlay**: 4-zone animated appear (100ms fade), Escape cancel, zone highlight rendering, pointer-aware hit testing. Integrated into `run_logic` and `draw_ui` end of app.rs.
- **Panel Access Bar**: Left-edge strip listing app's panel groups. Click→toggle panel (same path as Ctrl+1..3); drag→starts split wheel; right-click→toggle auto-hide. Hover dwell (150ms ease-out) expands collapsed bar. Buttons at 26pt height (WCAG AA target size).
- **Unified panel toggles**: `toggle_left_panel`/`toggle_inspector`/`toggle_bottom_panel` shared by Ctrl+1..3 shortcuts and Access Bar entries (F-607-T5).
- **Headless tests**: `split_wheel_escape_cancels_drag` and `split_wheel_release_commits_drop` added to `mod headless_tests` in app.rs.

### F-608 — Toolbar Customization (existing code, now wired)
- **Toolbar customize dialog**: 4-pane live-preview editor with command registry, drag-drop, live preview, keyboard navigation. Wired into app's update loop; on config change, `toolbar_manager.set_dirty()` triggers debounced profile save.

### Structural changes
- Added `split_wheel` and `access_bar` fields to `RubricApp` struct
- Removed `panel_shortcuts` field from `RubricApp` (handler inlined in `run_logic`)
- Added `toggle_left_panel`/`toggle_inspector`/`toggle_bottom_panel` helper methods
- Added `show_dropped_panel` private method for commit path
- Added `set_status` signature fix and toast duration constant
- Fixed API compatibility: `exact_size` instead of removed `exact_width` (egui 0.37)
- Added headless test module entries for split wheel lifecycle

### CI Verification
- All required checks green: check (fmt + clippy + tests), snapshot, a11y-contrast, a11y-focus-ring, a11y-density, a11y-harness, a11y-target-size, Secret scan, Personal data scan, Dependency review, Cargo deny, SBOM, packaging-plan, pr-author-is-dev.
- PR #277 merged to `main` (commit 56cc495913c9439e8a658db202ef908e3c5e500a).

### Pending (separate slices, after v0.1.0)
- 200ms profile application animation
- Profile import/export UI