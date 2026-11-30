# F-608 — Toolbar Customization implementation tickets

**Epic:** F-608 (extends F-6xx UI/UX polish)
**Spec:** [`docs/spec/toolbar-customization.spec.md`](../spec/toolbar-customization.spec.md)
**Reference:** [`docs/toolbar-command-reference.md`](../toolbar-command-reference.md)
**Status:** Draft — Pending Review (tickets ready once spec approved)
**Type:** Feature

> **Domain purity reminder.** The command registry, toolbar configuration model
> and its serde roundtrip live in `src/domain/` (`commands.rs`, `toolbar.rs`);
> egui panes, drag/drop and rendering stay in `src/ui/`. No local cargo; CI only.

---

## Current state (verified against `main`)

Substantial scaffolding exists but is **not integrated**:

| Module | Exists | Wired into `app.rs`? |
|--------|--------|----------------------|
| `domain/commands.rs` | yes | referenced by dialog/runtime |
| `domain/toolbar.rs` (`ToolbarProfileConfig`, lock state) | yes | referenced by `profile_store::build_profile_from_state` |
| `ui/toolbar_customize_dialog.rs` (4-pane dialog, `CommandCategory`, drag-drop) | yes | **no** |
| `ui/toolbar_runtime.rs` (`ToolbarConfig`, `ToolbarItem`, `ToolbarManager`, `ToolbarLockState`) | yes | **no** |
| `ui/toolbar.rs` | yes | used by the existing top bar |

`toolbar_customize_dialog` and `toolbar_runtime` are declared in `ui/mod.rs` but
never referenced from `app.rs` — they are orphan modules (guide §20). Also note:
the dialog currently defines **8** command categories, while the spec says "7";
`docs/toolbar-command-reference.md` already flags this discrepancy — resolve it
in F608-01 and update the reference.

---

## F608-01 — Wire the toolbar runtime + customization dialog into the shell

**Objective:** Make `ToolbarManager` and the customize dialog reachable from
`RubricApp`, render toolbars from the runtime config, and open the dialog from
Tools ▸ Toolbars ▸ Customize… / `Ctrl+Shift+T`.

**Target file paths**
- `apps/rubric/src/ui/app.rs` (`RubricApp` state, `draw_ui`, shortcut)
- `apps/rubric/src/ui/toolbar_runtime.rs`, `ui/toolbar_customize_dialog.rs`, `ui/toolbar.rs`, `ui/app_topbar.rs`
- `apps/rubric/src/ui/app_menu.rs` (Tools menu entry)

**Blocking dependencies:** F-606-03 (profile capture hook).

**Verifiable acceptance criteria** (AC-01)
- [ ] `Ctrl+Shift+T` (and Tools ▸ Toolbars ▸ Customize…) opens the 4-pane dialog with Categories focused and all categories listed (AC-01).
- [ ] The main UI renders toolbars from `ToolbarManager`'s config (live preview), not a hard-coded strip.
- [ ] At least one headless/integration test mutates `ToolbarManager` and asserts the rendered config (no GUI).
- [ ] Category count reconciled to the spec (7) or the spec updated; `docs/toolbar-command-reference.md` consistent — no orphan modules.

---

## F608-02 — Dialog panes: categories, commands, search, keyboard navigation

**Objective:** Categories with checkboxes filtering Commands; Commands showing
icon/name/shortcut and draggable; Toolbars with show/hide + lock icons; Items
showing the selected toolbar's tools; full keyboard navigation and `Ctrl+F`
search.

**Target file paths**
- `apps/rubric/src/ui/toolbar_customize_dialog.rs`, `apps/rubric/src/domain/commands.rs`

**Blocking dependencies:** F608-01.

**Verifiable acceptance criteria** (AC-02…AC-05)
- [ ] Unchecking "Markup Tools" hides those commands (AC-02).
- [ ] Checking two categories shows the union (AC-03).
- [ ] Tab / arrows / Enter move focus across panes and activate (AC-04).
- [ ] `Ctrl+F` + "calib" filters to "Calibrate Scale" (AC-05).

---

## F608-03 — Add/remove/reorder tools and dividers

**Objective:** Drag a command into Items to add at the drop position, reorder
within Items, remove via Delete or drag-back, and support a "Divider"
pseudo-command rendered as a separator.

**Target file paths**
- `apps/rubric/src/ui/toolbar_customize_dialog.rs`, `ui/toolbar_runtime.rs` (`ToolbarItem::{Tool,Divider,Spacer}`), `domain/commands.rs`

**Blocking dependencies:** F608-01.

**Verifiable acceptance criteria** (AC-06…AC-10)
- [ ] Drag "Area Measurement" into Items → appears in Main Toolbar at drop position; UI updates live (AC-06).
- [ ] Select + Delete removes it (AC-07).
- [ ] Drag "Length" above "Perimeter" reorders (AC-08).
- [ ] Drag "Divider" between tools renders a vertical separator (AC-09).
- [ ] Select divider + Delete removes it (AC-10).
- [ ] `ToolbarItem` roundtrip test (incl. Divider/Spacer).

---

## F608-04 — Toolbar show/hide and custom toolbar lifecycle

**Objective:** Checkbox show/hide applies immediately; New/Rename/Delete custom
toolbars; predefined toolbars (Main, Quick Access, Properties) cannot be deleted
or renamed.

**Target file paths**
- `apps/rubric/src/ui/toolbar_customize_dialog.rs`, `ui/toolbar_runtime.rs` (`ToolbarConfig { predefined, ... }`), `domain/toolbar.rs`

**Blocking dependencies:** F608-01.

**Verifiable acceptance criteria** (AC-11…AC-16, FR-10…FR-14)
- [ ] Unchecking Quick Access hides it immediately (AC-11).
- [ ] Checking Properties shows it (auto-show on selection) (AC-12).
- [ ] New Toolbar "Redaction Tools" + tools appears in the list and can be docked/floated (AC-13).
- [ ] Rename and Delete custom toolbars update the list and UI; Delete confirms (AC-14, AC-15).
- [ ] Delete is disabled for predefined toolbars (AC-16, FR-14).

---

## F608-05 — Quick Access Area rules

**Objective:** Quick Access supports 5–12 tools, grows/shrinks dynamically,
survives profile switches unless explicitly configured, supports drag-reorder and
dividers.

**Target file paths**
- `apps/rubric/src/ui/toolbar_runtime.rs` (Quick Access rendering), `ui/toolbar_customize_dialog.rs`, `domain/toolbar.rs`

**Blocking dependencies:** F608-03.

**Verifiable acceptance criteria** (AC-17…AC-19, FR-15…FR-19)
- [ ] Adding "Stamp Presets" to Quick Access shows it top-right (AC-17).
- [ ] Adding a 4th tool expands the area (AC-18).
- [ ] Dragging reorders within Quick Access (AC-19).
- [ ] Count is clamped to 5–12 with a clear message outside the range (FR-15).
- [ ] Quick Access tools are not hidden by a profile switch unless the profile configures it (FR-17).

---

## F608-06 — Properties toolbar structure and auto-show

**Objective:** Fixed properties structure (Color, Line Weight, Opacity, Fill,
Font Family/Size, Line Style, Arrow Style), auto show/hide on markup selection,
and a show/hide checkbox in the dialog that controls the auto-show behaviour.

**Target file paths**
- `apps/rubric/src/ui/toolbar_runtime.rs`, `ui/app_topbar.rs`, `ui/app_inspector.rs` (selection signal), `ui/toolbar_customize_dialog.rs`

**Blocking dependencies:** F608-01.

**Verifiable acceptance criteria** (FR-20…FR-23, AC-12)
- [ ] Properties toolbar structure is fixed (no add/remove of fields) (FR-20).
- [ ] Appears on markup selection and hides on deselection (FR-21).
- [ ] Appears in the Toolbars list with a show/hide checkbox controlling auto-show (FR-22, AC-12).
- [ ] Shows Color/Line Weight/Opacity/Fill/Font/Line Style/Arrow Style context-dependently (FR-23).

---

## F608-07 — Global lock and per-toolbar unlock

**Objective:** "Lock Toolbars" hides all handles and prevents movement; custom
toolbars get an independent Unlock toggle while global lock is active; locked
toolbars take minimal vertical space; lock state persists per profile.

**Target file paths**
- `apps/rubric/src/ui/toolbar_runtime.rs` (`ToolbarLockState`, `ToolbarManager`), `ui/toolbar_customize_dialog.rs`, `domain/toolbar.rs`

**Blocking dependencies:** F608-01.

**Verifiable acceptance criteria** (FR-24…FR-27)
- [ ] Lock hides handles and blocks all movement (FR-24).
- [ ] Per-custom-toolbar Unlock overrides global lock (FR-25).
- [ ] Locked toolbars use minimal vertical space (FR-26).
- [ ] Lock state persists per profile (FR-27).

---

## F608-08 — Per-profile persistence, debounced save, reset

**Objective:** Persist all toolbar configuration (visibility, order, custom
toolbars, Quick Access, lock state) into the active profile, restore on apply,
debounce-save on change (500ms), and support "Reset to Defaults" / "Reset All
Profiles".

**Target file paths**
- `apps/rubric/src/ui/toolbar_runtime.rs` (`ToolbarManager::dirty`), `ui/profile_applicator.rs`, `data/profile_store.rs` (`build_profile_from_state` toolbar branch), `domain/toolbar.rs`, `ui/toolbar_customize_dialog.rs`

**Blocking dependencies:** F-606-03, F608-01…F608-07.

**Verifiable acceptance criteria** (FR-31…FR-37)
- [ ] Full toolbar config round-trips through a profile; applying a profile restores it (FR-31, FR-32, AC group 6).
- [ ] Saving a profile includes current toolbar state (FR-33) — `build_profile_from_state` no longer passes `None`.
- [ ] Changes auto-save to the active profile, debounced 500ms (FR-35) — deterministic test on the debounce timer.
- [ ] Reset to Defaults restores the active profile's factory toolbar config (FR-36).
- [ ] Reset All Profiles restores all profiles with confirmation (FR-37).
- [ ] Predefined profiles define workflow-appropriate default toolbars (FR-34).
- [ ] No dead code; the chain is reachable from `apply_profile` and `build_profile_from_state`.

---

## Cross-ticket definition of done

- [ ] CI green (fmt, clippy `-D warnings`, tests, snapshot, a11y, secret + personal-data scans); run ID recorded.
- [ ] `docs/toolbar-command-reference.md`, `docs/user-guide/toolbar-customization.md`, `CHANGELOG.md`, `PROGRESS.md`, `ROADMAP.md`, `REQUIREMENTS_TRACEABILITY.md` updated.
- [ ] Category-count discrepancy resolved and documented.
- [ ] Every new type has serde + unit coverage; no panics in domain logic.
- [ ] Modules are integrated (no orphan files), per guide §20.
