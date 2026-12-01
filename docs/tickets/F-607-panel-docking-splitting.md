# F-607 Panel Docking & Splitting Implementation Tasks

## Status: NOT STARTED

## Overview
Implement panel docking, recursive splitting, floating panels, Panel Access Bar, and keyboard shortcuts per `docs/spec/panel-docking-splitting.spec.md`.

## Domain Layer (Already Implemented)
- `apps/rubric/src/domain/panel.rs` — PanelId, DockLocation, SplitOrientation, SplitTree, TabGroup, FloatingPanel, FloatingMode, PanelAccessBarState, PanelLayout, DockedPanel, predefined_layouts ✓
- `apps/rubric/src/domain/workspace.rs` — WorkspaceState, Region, FloatState, SplitState ✓

## UI Layer (Partial Implementation)

### Already Implemented
- `apps/rubric/src/ui/panel_manager.rs` — PanelManager with basic dock/split/float/tab operations
- `apps/rubric/src/ui/dock_strip.rs` — Dock strip rendering (basic)
- `apps/rubric/src/ui/floating_panel.rs` — Floating panel window
- `apps/rubric/src/ui/panel_access_bar.rs` — Panel Access Bar (basic)
- `apps/rubric/src/ui/panel_shortcuts.rs` — Keyboard shortcuts (basic)

### Missing Per Spec

## Tickets

### F-607-T1: Recursive Split Tree in UI
**Objective**: Implement recursive split tree rendering in dock strips (SplitTree with horizontal/vertical splits, ratio handling, depth limit 4)
**Target files**: `apps/rubric/src/ui/dock_strip.rs`, `apps/rubric/src/ui/panel_manager.rs`
**Dependencies**: Domain SplitTree already implemented
**Acceptance Criteria**:
- AC-01: Drag panel into zone → creates split with correct orientation
- AC-02: Split divider draggable with live ratio update
- AC-03: Split tree depth limited to 4 levels
- AC-04: Split ratio persisted in profile
- AC-05: Minimum panel size enforced (200px)

### F-607-T2: Split Wheel Overlay
**Objective**: Implement SplitWheelOverlay for drag-and-drop docking
**Target files**: `apps/rubric/src/ui/split_wheel.rs`, `apps/rubric/src/ui/panel_manager.rs`
**Dependencies**: F-607-T1
**Acceptance Criteria**:
- AC-03: 4-zone overlay appears on drag over docked panel
- AC-04: Zone highlight with drop preview
- AC-05: Animated appear/disappear (100ms)
- AC-06: Keyboard cancel (Escape)

### F-607-T3: Floating Panel Windows with Monitor Awareness
**Objective**: Implement FloatingPanelWindow with windowed/overlay modes, monitor tracking, and multi-monitor restoration
**Target files**: `apps/rubric/src/ui/floating_panel.rs`, `apps/rubric/src/ui/panel_manager.rs`
**Dependencies**: Domain FloatingPanel, FloatingMode
**Acceptance Criteria**:
- AC-07: Floating panel creation with mode toggle
- AC-08: Title bar with mode toggle, move-to-dock menu, close
- AC-09: Tab support within floating window
- AC-10: Resize handles (all edges/corners)
- AC-11: Position/size persistence
- AC-12: Monitor-aware restoration (fallback to primary)
- AC-13: 2nd monitor float on dual-monitor setup

### F-607-T4: Panel Access Bar with Auto-Hide
**Objective**: Implement auto-hide animation and keyboard navigation for Panel Access Bar
**Target files**: `apps/rubric/src/ui/panel_access_bar.rs`, `apps/rubric/src/ui/panel_manager.rs`
**Dependencies**: Domain PanelAccessBarState
**Acceptance Criteria**:
- AC-14: Auto-hide: collapsed strip (32px) → expanded on hover (48px)
- AC-15: Animation: 150ms ease-out
- AC-16: Right-click context menu: Auto-Hide toggle
- AC-17: Keyboard navigation (Up/Down arrows, Enter to toggle)
- AC-18: Tooltip with name + shortcut

### F-607-T5: Keyboard Shortcuts for Panels
**Objective**: Implement Ctrl+1..7 shortcuts with toggle/focus/hide behavior
**Target files**: `apps/rubric/src/ui/panel_shortcuts.rs`, `apps/rubric/src/ui/panel_manager.rs`
**Dependencies**: Domain PanelId.default_shortcut()
**Acceptance Criteria**:
- AC-23: Shortcut toggle hidden → shows panel
- AC-24: Shortcut toggle visible/not focused → focuses panel
- AC-25: Shortcut toggle focused → hides panel
- AC-26: Shortcut customization in Preferences

### F-607-T6: Profile Integration for Panel Layout
**Objective**: Full profile integration for panel layout (save/restore dock strips, split trees, floating panels, access bar state)
**Target files**: `apps/rubric/src/ui/panel_manager.rs`, `apps/rubric/src/data/profile_store.rs`, `apps/rubric/src/ui/profile_applicator.rs`
**Dependencies**: Domain PanelLayout, WorkspaceState, predefined_layouts
**Acceptance Criteria**:
- AC-27: Profile saves layout (left/right/bottom strips, splits, tabs, floating panels, access bar)
- AC-28: Profile restores layout
- AC-29: Float position restore on dual-monitor
- AC-30: Monitor missing fallback

### F-607-T7: Predefined Profile Layouts
**Objective**: Verify predefined layouts match spec (Default, Review, Measurement, Markup, Minimal, Presentation)
**Target files**: `apps/rubric/src/domain/panel.rs` (predefined_layouts), `apps/rubric/src/domain/predefined_profiles.rs`
**Dependencies**: F-607-T6
**Acceptance Criteria**:
- AC-31: Default profile layout correct
- AC-32: Review profile layout correct
- AC-33: Measurement profile layout correct
- AC-34: Markup profile layout correct
- AC-35: Minimal profile layout correct
- AC-36: Presentation profile layout correct

### F-607-T8: Error Handling & Edge Cases
**Objective**: Implement error handling per spec section 5
**Target files**: `apps/rubric/src/ui/panel_manager.rs`, `apps/rubric/src/ui/dock_strip.rs`, `apps/rubric/src/ui/floating_panel.rs`
**Acceptance Criteria**:
- Panel below minimum size → divider stops, tooltip
- Recursive split depth exceeded (4) → "Maximum split depth (4) reached"
- Floating panel monitor lost → auto-place on primary
- Panel Access Bar icon missing → hidden, reappears when shown
- Shortcut conflict → "Shortcut Ctrl+X already used by Y"
- Profile layout corrupt → "Panel layout in profile 'X' invalid. Using Default."

### F-607-T9: Tests
**Objective**: Unit and integration tests per spec section 6.10
**Target files**: `apps/rubric/src/ui/dock_strip.rs`, `apps/rubric/src/ui/panel_manager.rs`, `apps/rubric/src/ui/floating_panel.rs`, `tests/`
**Acceptance Criteria**:
- Unit: SplitTree serialization, recursive split logic
- Unit: Dock/split/float state transitions
- Unit: PanelLayout profile round-trip
- Integration: Drag-drop docking, split wheel, tab grouping
- Integration: Floating panel creation, mode toggle, dock return
- Integration: Panel Access Bar auto-hide, shortcuts
- Integration: Profile switch restores complete layout
- Integration: Monitor loss graceful handling
- E2E: User creates 3-panel split, saves profile, restarts, layout restored
- Accessibility: Keyboard nav, screen reader labels, focus management
- Performance: Layout restore < 500ms, split drag 60fps

### F-607-T10: Documentation
**Objective**: Update user guide and schema docs
**Target files**: `docs/user-guide/panel-docking.md`, `docs/panel-layout-schema.md`, `CHANGELOG.md`, `ROADMAP.md`
**Dependencies**: All F-607 tickets complete
**Acceptance Criteria**:
- User guide with animated GIFs
- JSON schema for panel layout
- CHANGELOG entry
- ROADMAP.md F-607 marked complete