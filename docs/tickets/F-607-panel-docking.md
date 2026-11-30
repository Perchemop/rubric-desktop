# F-607 — Panel Docking & Splitting implementation tickets

**Epic:** F-607 (extends F-6xx UI/UX polish)
**Spec:** [`docs/spec/panel-docking-splitting.spec.md`](../spec/panel-docking-splitting.spec.md)
**Schema doc:** [`docs/panel-layout-schema.md`](../panel-layout-schema.md)
**Status:** Draft — Pending Review (tickets ready once spec approved)
**Type:** Feature

> **Domain purity reminder.** Dock/split geometry, the split tree, and profile
> (de)serialisation are pure `src/domain/` logic with serde roundtrip tests. egui
> drag/drop, windows and overlays stay in `src/ui/`. No local cargo; CI only.

---

## Current state (verified against `main`)

The domain model and most UI modules exist but are **not integrated**:

| Module | Exists | Wired into `app.rs`? |
|--------|--------|----------------------|
| `domain/panel.rs` (`PanelLayout`, `DockedPanel`, `SplitTree`, `FloatingMode`, `PanelAccessBarState`, `from_workspace`/`to_workspace`) | yes | n/a |
| `domain/workspace.rs` (`WorkspaceState`, `Region`, `FloatState`, `PanelId`) | yes | `persisted_workspace` field only |
| `ui/panel_manager.rs` (`PanelManager`, `SplitZone`) | yes | **no** |
| `ui/dock_strip.rs` (`render_bottom_strip`, `render_split_tree`) | yes | **no** |
| `ui/floating_panel.rs` (`FloatingPanelState`, `FloatMode`) | yes | **no** |
| `ui/panel_access_bar.rs` (`show`) | yes | **no** |
| `ui/panel_shortcuts.rs` (`handle`) | yes | **no** |
| `ui/split_wheel.rs` (`render`) | yes | **no** |

All eight modules are declared in `ui/mod.rs` but only referenced by each other —
none is reachable from `app.rs`. Under the dead-code prohibition (guide §20) this
is the first thing to fix: wiring an existing module into the shell is the
prerequisite for every AC below.

---

## F607-01 — Wire the panel system into the app shell

**Objective:** Make `PanelManager`, the dock strips, floating panels, access bar,
shortcuts and split wheel reachable from `RubricApp`: own a `PanelManager`,
render the strips inside the canvas area, route drag events, and persist to
`persisted_workspace`.

**Target file paths**
- `apps/rubric/src/ui/app.rs` (`RubricApp` state, `draw_ui`)
- `apps/rubric/src/ui/panel_manager.rs`, `dock_strip.rs`, `floating_panel.rs`, `panel_access_bar.rs`, `panel_shortcuts.rs`, `split_wheel.rs`
- `apps/rubric/src/ui/mod.rs`

**Blocking dependencies:** F-606-03 (profile apply/capture hook).

**Verifiable acceptance criteria**
- [ ] `RubricApp` owns a `PanelManager` whose `workspace` initialises from `persisted_workspace` and is written back on change (no orphan module).
- [ ] Dock strips, floating windows, access bar and split overlay render from the manager (reachable from `draw_ui`).
- [ ] At least one integration test exercises manager mutation end-to-end (no GUI needed: mutate `PanelManager` via its public ops and assert `WorkspaceState`).
- [ ] No module remains unreferenced from the shell.

---

## F607-02 — Edge docking (left/right/bottom) and tab groups

**Objective:** Dragging a panel tab to the left/right/bottom edge docks it in that
strip, creating the strip when absent and adding a tab group when present.

**Target file paths**
- `apps/rubric/src/ui/panel_manager.rs` (dock ops), `ui/dock_strip.rs` (drop zones, tab bars), `ui/app.rs` (drag routing)
- `apps/rubric/src/domain/panel.rs` / `workspace.rs` (region assignment, tab order)

**Blocking dependencies:** F607-01.

**Verifiable acceptance criteria** (AC-01…AC-04)
- [ ] Drag Thumbnails to left edge → docks left, strip created if needed (AC-01).
- [ ] Drag Properties to right edge → docks right (AC-02).
- [ ] Drag Markups List to bottom edge → docks bottom (AC-03).
- [ ] Drag Tool Chest into the Layers tab area → becomes a tab; tab bar appears (AC-04).
- [ ] Records deserialize/serialize with a serde roundtrip test.

---

## F607-03 — Tab reorder, close, move-to-float, duplicate, rename

**Objective:** Tab bars support drag-reorder, right-click context menu (Close,
Move to New Float, Duplicate, Rename for custom panels), and `Ctrl+Tab` /
`Ctrl+Shift+Tab` cycling.

**Target file paths**
- `apps/rubric/src/ui/dock_strip.rs` (tab bar + context menu), `ui/panel_shortcuts.rs`, `ui/panel_manager.rs`

**Blocking dependencies:** F607-02.

**Verifiable acceptance criteria** (AC-05…AC-06, FR-19…FR-21)
- [ ] Dragging Layers left of Thumbnails reorders tabs (AC-05).
- [ ] Right-click Tool Chest → Close hides it, Layers remains (AC-06).
- [ ] Right-click offers Move to New Float / Duplicate / Rename (rename custom only) (FR-20).
- [ ] Ctrl+Tab / Ctrl+Shift+Tab cycles tabs in the focused strip (FR-21).

---

## F607-04 — 4-zone split wheel, recursive splits, draggable dividers

**Objective:** Dropping a tab over an existing docked panel shows a 4-zone
split indicator; dropping splits the target vertically/horizontally; splits are
recursive and resizable with a ≥200px minimum.

**Target file paths**
- `apps/rubric/src/ui/split_wheel.rs` (`render`, zone hit-testing), `ui/panel_manager.rs` (`SplitZone` apply), `ui/dock_strip.rs` (`render_split_tree`)
- `apps/rubric/src/domain/panel.rs` (`SplitTree`, split ratios, min-size clamp)

**Blocking dependencies:** F607-02.

**Verifiable acceptance criteria** (AC-07…AC-12)
- [ ] Over a docked panel → 4-zone indicator centred on the target (FR-09).
- [ ] Left/right zone → vertical split with the dragged panel on the dropped side (AC-07, AC-08).
- [ ] Top/bottom zone → horizontal split (AC-09, AC-10).
- [ ] Recursive split produces a three-pane layout with two dividers (AC-11).
- [ ] Divider drag resizes with a 200px minimum enforced (AC-12).
- [ ] `SplitTree` has serde roundtrip and min-size clamp unit tests.

---

## F607-05 — Floating panels (windowed/overlay), resize, tabs, context menu, monitor persistence

**Objective:** Dragging a tab to the workspace centre creates a floating panel;
support Windowed and Overlay modes, edge/corner resize, tab groups, a title-bar
context menu, and per-profile position/size/mode persistence (monitor-aware).

**Target file paths**
- `apps/rubric/src/ui/floating_panel.rs`, `ui/panel_manager.rs`, `ui/app.rs`
- `apps/rubric/src/domain/panel.rs` (`FloatingPanel`, `FloatingMode`), `domain/workspace.rs` (`FloatState`)

**Blocking dependencies:** F607-01, F607-04; F-606-03 for persistence.

**Verifiable acceptance criteria** (FR-22…FR-28)
- [ ] Centre drop creates a floating panel (FR-22).
- [ ] Windowed and Overlay modes both render; mode is user-selectable per panel (FR-23).
- [ ] Edge/corner resize works (FR-24).
- [ ] Position/size remembered within the session (FR-25).
- [ ] Dragging a tab into a floating panel adds it as a tab (FR-26).
- [ ] Title-bar right-click offers Windowed/Overlay, Move to Dock (L/R/B), Close (FR-27).
- [ ] Position/size/mode persist per profile; second-monitor positions restore when the monitor layout is unchanged (FR-28, FR-44).

---

## F607-06 — Panel Access Bar and panel keyboard shortcuts

**Objective:** Left-edge icon strip toggling panel visibility, with auto-hide,
active-state icons and tooltips; configurable per-panel shortcuts with the
hidden→show / visible→focus / focused→hide cycle.

**Target file paths**
- `apps/rubric/src/ui/panel_access_bar.rs`, `ui/panel_shortcuts.rs`, `ui/app.rs`
- `apps/rubric/src/domain/panel.rs` (`PanelAccessBarState`), `domain/theme.rs` (shortcut prefs)

**Blocking dependencies:** F607-01.

**Verifiable acceptance criteria** (FR-29…FR-39)
- [ ] Access bar sits on the left edge outside dock strips (FR-29).
- [ ] Every dockable panel has an icon; click toggles visibility (FR-30, FR-31).
- [ ] Auto-hide collapses to a thin strip and expands on hover; state persisted per profile (FR-32, FR-33).
- [ ] Icons show active state and a tooltip with name + shortcut (FR-34, FR-35).
- [ ] Defaults: Ctrl+1…Ctrl+7 map to Thumbnails/Layers/Tool Chest/Markups/Properties/Stamps/Measurements; hidden→show, visible→focus, focused→hide (FR-36, FR-37, FR-39).
- [ ] Shortcuts are configurable and persisted (FR-38).

---

## F607-07 — Persist and restore the complete layout via profiles

**Objective:** Serialise the whole panel layout into the active profile and
restore it on apply within 500ms (visibility, strip sizes, tab groups, split
tree, floating panels, access-bar auto-hide).

**Target file paths**
- `apps/rubric/src/domain/panel.rs` (`from_workspace`/`to_workspace` completion), `data/profile_store.rs` (capture), `ui/profile_applicator.rs` (restore)
- `apps/rubric/src/domain/workspace.rs`

**Blocking dependencies:** F-606-03, F607-01…F607-06.

**Verifiable acceptance criteria** (FR-40…FR-44, AC group 4)
- [ ] Complete layout (strips, assignments, tab groups, split tree, floating position/size/mode, access-bar auto-hide) serialises into the profile (FR-40).
- [ ] Applying a profile restores the layout in < 500ms (FR-41) — benchmark/assert in CI where practical.
- [ ] Hidden panels stay hidden across load; sizes/ratios restored; floating state restored per profile (FR-42…FR-44).
- [ ] `PanelLayout` roundtrip preserves a non-trivial layout — serde test.
- [ ] No dead code; the whole chain is reachable from `apply_profile` and `build_profile_from_state`.

---

## Cross-ticket definition of done

- [ ] CI green (fmt, clippy `-D warnings`, tests, snapshot, a11y, secret + personal-data scans); run ID recorded.
- [ ] `docs/panel-layout-schema.md`, `CHANGELOG.md`, `PROGRESS.md`, `ROADMAP.md`, `REQUIREMENTS_TRACEABILITY.md` updated.
- [ ] Every new type has serde + unit coverage; no panics in domain logic.
- [ ] Modules are integrated (no orphan files), per guide §20.
