# F-606 — Profile System implementation tickets

**Epic:** F-606 (Profile/Workspace System)
**Spec:** [`docs/spec/profile-workspace-system.spec.md`](../spec/profile-workspace-system.spec.md)
**Schema doc:** [`docs/profile-schema.md`](../profile-schema.md)
**Status:** Ready — atomic tickets below
**Type:** Feature + Fix

This file splits the remaining F-606 work into atomic tickets. Each ticket is
independently reviewable, carries its own verifiable acceptance criteria taken
from the spec's AC tables (§4), and lists the dependencies that must be merged
first.

> **Domain purity reminder.** `apps/rubric/src/domain/` stays pure (no egui, no
> I/O, no panics). Migration and schema logic live in `data/profile_migration.rs`
> and must be pure/deterministic; UI wiring lives in `ui/`. Every new type needs a
> serde roundtrip test, and every new behaviour needs a headless unit test in the
> module's `#[cfg(test)]` block. No cargo command is run locally; verification is
> CI only.

---

## Current state (verified against `main`)

### Already implemented

| Area | Where | Notes |
|------|-------|-------|
| `Profile` domain model (schema version, id, name, description, timestamps, `is_predefined`, panel/toolbar/measurement/canvas/theme) | `domain/profile.rs` | camelCase serde; FR-16 fields present as flat fields (documented deviation from the spec's `ui_layout` grouping) |
| Constants (`MAX_PROFILES=50`, warn 45, name 64, desc 256, extension) | `domain/profile.rs` | values only; not enforced yet |
| Four predefined profiles (Default/Review/Measurement/Markup) | `domain/predefined_profiles.rs` | FR-08 met |
| `ProfileStore` CRUD + atomic write (temp → rename) + export | `data/profile_store.rs` | list/load/save/delete/export/import present |
| Migration entry point + newer-schema refusal | `data/profile_migration.rs` | registry empty; newer-version refusal works |
| Manage Profiles dialog (list/type/modified, search, rename, delete, duplicate, export, import, set default) | `ui/profile_manager_dialog.rs` | import/export UI present; preview pane is a text placeholder |
| Save Profile dialog | `ui/save_profile_dialog.rs` | name/desc/active checkbox present |
| Profiles menu (list, apply, Manage, Save Current Layout) | `ui/app_menu.rs` (lines ~574–605) | apply only applies theme |
| Auto-save prompt dialog + close handler | `ui/auto_save_profile.rs`, `ui/app.rs` (~2755–2795) | preference not persisted; saves default layout |
| Profile applicator | `ui/profile_applicator.rs` | **theme only** — every other facet ignored |

### Missing or incorrect (the work below)

1. **Storage location** — `profiles_dir()` uses `ProjectDirs::data_dir()` (Linux: `~/.local/share/rubric`), not the spec's config dir (`~/.config/rubric/profiles/`, Windows `%APPDATA%\Rubric\profiles\`). FR-14.
2. **First-run predefined write** — `ProfileStore::initialize()` exists but is never called; startup does `ProfileStore::new().expect(...)` (also a panic path). FR-17 / NFR-06 / AC-20.
3. **Profile application + capture** — `apply_profile()` only sets theme; `build_profile_from_state()` callers pass `PanelLayout::default()`, `None`, and default measurement/canvas, so saving a profile writes a hollow layout. FR-01/FR-02/FR-23, AC-01…AC-04.
4. **Auto-save preference + semantics** — preference is stored in egui temp memory (lost on restart), and "Don't Ask Again" is treated as "No". FR-21/FR-22/FR-23, AC-16…AC-18.
5. **Schema migration** — `MIGRATIONS` registry is empty and `migrate_v1_to_v2` is `#[allow(dead_code)]`. FR-24/FR-25, AC-13/AC-14.
6. **Import/export validation** — no profile-count limit, no duplicate handling, corrupt-file warning not surfaced, newer-version message lacks version + "please update". FR-06/FR-07/FR-26, AC-11…AC-15/AC-19/AC-21.
7. **Hover preview in Profiles menu** — not implemented (only the manager dialog's placeholder text). FR-18, AC-05.
8. **Switch animation** — no animation or reduced-motion infrastructure. FR-20.
9. **Active-profile persistence + startup load** — `ProfileStore::get_active_profile`/`set_active_profile` are TODO stubs; startup does not apply the last-used profile; "Set Default" writes memory only. FR-03, AC-10.

---

## F606-01 — Store profiles under the platform config directory

**Objective:** Make `profiles_dir()` resolve to the spec-mandated per-user
location: `~/.config/rubric/profiles/` (Linux/macOS) and
`%APPDATA%\Rubric\profiles\` (Windows), creating it when missing.

**Target file paths**
- `apps/rubric/src/data/profile_store.rs` (`profiles_dir`, `profile_path`, `initialize`, `save_profile_to_path`)
- `apps/rubric/src/data/prefs.rs` (share the `config_dir` pattern; keep both files in one directory family)

**Blocking dependencies:** none.

**Verifiable acceptance criteria**
- [ ] `profiles_dir()` resolves from `ProjectDirs::config_dir()` (falling back to `$HOME/.config/rubric`), appending `profiles`, so on Linux the path is `~/.config/rubric/profiles` — unit test asserts the suffix and that it matches `prefs_config_path().parent()`.
- [ ] `initialize()` creates the directory tree when absent (`fs::create_dir_all`) — unit test with a temp dir.
- [ ] `save_profile_to_path` no longer calls `.unwrap()` on `path.file_name()`; a path without a file name returns `DataError::Path` instead of panicking (never-crash discipline).
- [ ] Existing profiles written at the old data-dir location are still loadable, or a one-line migration note is added to `docs/profile-schema.md` (choose the non-destructive path: read-through fallback).
- [ ] Serde/no-domain change: domain untouched; `cargo test -p rubric` (CI) green.

---

## F606-02 — Write predefined profiles on first run; graceful startup

**Objective:** Call `ProfileStore::initialize()` during app startup so the four
predefined profiles are written to disk when missing (FR-17), and replace the
startup `.expect()` panic with a recoverable fallback (NFR-04, never-crash).

**Target file paths**
- `apps/rubric/src/ui/app.rs` (constructor around line 685; `profile_store` init)
- `apps/rubric/src/data/profile_store.rs` (`initialize`, `Default`)

**Blocking dependencies:** F606-01 (same directory resolution).

**Verifiable acceptance criteria** (AC-20)
- [ ] Given no profile directory, when the app starts, then the directory is created and all four predefined `.rubric-profile` files are written — headless test calls `initialize()` on a temp config root and asserts four files exist with valid JSON (`schema_version` present).
- [ ] Given the profiles already exist, when the app starts again, then predefined files are **not** overwritten (idempotent) — test asserts `modified_at` is unchanged across a second `initialize()`.
- [ ] Startup no longer panics when the store cannot be created; on failure the app logs/sets an error status and continues with a default in-memory store — test asserts `RubricApp` construction does not panic with an unwritable config path.
- [ ] `initialize()` failure is surfaced (status or log), never silent.

---

## F606-03 — Apply a full profile and capture real UI state

**Objective:** Make `apply_profile()` apply every facet the profile captures
(panel/workspace layout, theme, measurement defaults, canvas settings; toolbar
layout handed to F-608), and make saving/auto-saving serialise the **current**
UI state rather than defaults. This is the foundation the remaining tickets
depend on.

**Target file paths**
- `apps/rubric/src/ui/profile_applicator.rs` (`apply_profile`)
- `apps/rubric/src/ui/app.rs` (`persisted_workspace`, `ui.*_visible`, `set_theme`, measurement/canvas state)
- `apps/rubric/src/data/profile_store.rs` (`build_profile_from_state` callers)
- `apps/rubric/src/ui/save_profile_dialog.rs`, `apps/rubric/src/ui/auto_save_profile.rs` (callers)
- `apps/rubric/src/domain/panel.rs` (`PanelLayout::to_workspace` / `from_workspace` already exist)

**Blocking dependencies:** F606-01. Partial: F-607 for live dock/split edits and
F-608 for toolbar capture — until those land, apply/capture the subset the app
actually models (`persisted_workspace`, panel visibility, theme, measurement
defaults, canvas zoom).

**Verifiable acceptance criteria** (AC-01…AC-04)
- [ ] Applying "Review" sets Left=Thumbnails+Bookmarks, Right=Markups List+Properties, Bottom=Status — headless test applies the profile and asserts the resulting workspace regions/visibility.
- [ ] Applying "Measurement" sets rulers visible, grid enabled with snap, Left=Layers+Tool Chest, Right=Properties+Measurements — unit test on `MeasurementDefaults`/`CanvasSettings` mapping.
- [ ] Applying "Markup" yields Tool Chest+Stamps left, Properties+Layers right, max canvas — test.
- [ ] Applying "Default" returns the balanced factory layout — test.
- [ ] `build_profile_from_state` is fed from live state (workspace, theme, measurement defaults, canvas) at every call site; a save→reload roundtrip preserves a non-default layout — headless integration test.
- [ ] Applying a profile never panics on malformed/partial layout; returns `Result` and reports a status on failure (NFR-04).
- [ ] Toolbar application is delegated to a clearly marked hook consumed by F-608-08 (no silent drop).

---

## F606-04 — Persist the auto-save preference and fix close semantics

**Objective:** Store `auto_save_profile: Option<bool>` in `AppPrefs` (persisted in
`prefs.json`), implement the three-way first-close prompt correctly, and have
"Don't Ask Again" remember the user's Yes/No choice without re-prompting
(FR-21/FR-22/FR-23).

**Target file paths**
- `apps/rubric/src/domain/theme.rs` (`AppPrefs` struct + `Default`)
- `apps/rubric/src/data/prefs.rs` (roundtrip test)
- `apps/rubric/src/ui/auto_save_profile.rs` (`preference`/`set_preference`/`draw`)
- `apps/rubric/src/ui/app.rs` (close handler)

**Blocking dependencies:** F606-03 (auto-save must serialise real state).

**Verifiable acceptance criteria** (AC-16…AC-18)
- [ ] `AppPrefs` gains `#[serde(default)] pub auto_save_profile: Option<bool>`; legacy `prefs.json` without it loads as `None` — roundtrip + legacy-load tests.
- [ ] Fresh install (preference `None`), graceful close → dialog "Update active profile with current layout?" with Yes / No / Don't Ask Again — test drives the state machine.
- [ ] "Don't Ask Again" records the Yes/No choice and never prompts again; the chosen value is persisted across restart — test.
- [ ] Enabled + graceful close → active profile updated silently with **real** current state (depends on F606-03); disabled → no update and no prompt — tests.
- [ ] On unclean termination (panic/abort) no auto-save runs (panic hook disables it) — documented and covered by a test that sets the "panicking" flag then asserts no write.
- [ ] The unsaved-project quit veto still takes precedence over the profile prompt (regression test).

---

## F606-05 — Register real schema migrations and version-aware errors

**Objective:** Populate the migration registry with pure, deterministic
`u32 → u32` functions, chain them, and give schema-version mismatches the user
messages from the spec's error table (older → auto-migrate + data-loss warning;
newer → refuse with the required version and "please update").

**Target file paths**
- `apps/rubric/src/data/profile_migration.rs` (`MIGRATIONS`, `migrate`, `migrate_profile`, remove `#[allow(dead_code)]`)
- `apps/rubric/src/data/error.rs` (`UnsupportedSchema` message / a profile-specific newer-version variant)
- `apps/rubric/src/data/profile_store.rs` (`load_profile`, `import_profile` surface the warning)

**Blocking dependencies:** none (independent of F606-01…04).

**Verifiable acceptance criteria** (AC-13…AC-14)
- [ ] `MIGRATIONS` registers at least the v1→v2 step; `migrate(from, to)` applies the full chain v1→v2→…→current — unit tests per step, full chain, and idempotency (`migrate(migrate(x))` stable).
- [ ] Older schema import auto-migrates and surfaces "Profile 'X' migrated from vA.B to vC.D. Some settings reset." when a migration drops/renames a field — test asserts the warning is produced when data loss is possible.
- [ ] Newer schema import/load is refused with a message containing the required version and the words "Please update" — test asserts `DataError` display includes the version.
- [ ] Migration functions are pure: no I/O, no panics; malformed input returns `Err` — test with missing/!typed fields.
- [ ] `docs/profile-schema.md` migration section updated to match the registry.

---

## F606-06 — Import/export validation, limits, and corrupt-file handling

**Objective:** Complete the import/export contract: enforce the profile limit,
detect duplicate names (case-insensitive), skip and warn on corrupt files, and
keep export of a predefined profile as a writable custom copy.

**Target file paths**
- `apps/rubric/src/data/profile_store.rs` (`import_profile`, `list_profiles`, `export_profile`, `save_profile`)
- `apps/rubric/src/data/error.rs` (`ProfileLimit`, `ProfileDuplicate` already defined — start constructing them)
- `apps/rubric/src/ui/profile_manager_dialog.rs` (surface errors/limit, disable Import when full)

**Blocking dependencies:** F606-05 (migration-aware import messaging).

**Verifiable acceptance criteria** (AC-11…AC-15, AC-19, AC-21)
- [ ] Export a custom profile writes valid pretty JSON including `schema_version` (AC-11) — roundtrip test.
- [ ] Import a valid file adds it to the list and it loads (AC-12) — test.
- [ ] Import of an older-schema file auto-migrates (F606-05) (AC-13) — test.
- [ ] Import of a newer-schema file is refused with the version message (AC-14) — test.
- [ ] Exporting a predefined profile produces a **non-predefined** copy named "… (copy)" (AC-15) — test.
- [ ] Corrupt JSON is skipped with a warning and does not abort listing; "Default" still loads (AC-19) — test.
- [ ] At 50 profiles a 50th creation is blocked with "Maximum 50 profiles reached…"; at 45 a warning is produced (AC-21, NFR-07) — test.
- [ ] Duplicate name (case-insensitive) is blocked with "Profile 'X' already exists…" — test.
- [ ] Missing file → "Profile file not found."; missing `schema_version` → "Selected file is not a valid Rubric profile." — tests.

---

## F606-07 — Hover preview in the Profiles menu

**Objective:** Show a tooltip on hover in the Profiles menu with the profile's
name, description, and layout summary (panels, rulers, grid), rendered in < 100ms
(NFR-10).

**Target file paths**
- `apps/rubric/src/ui/app_menu.rs` (Profiles submenu, ~line 574)
- `apps/rubric/src/domain/profile.rs` (add a pure `layout_summary()` / `preview_text()` helper with unit tests)

**Blocking dependencies:** F606-03 (summary must reflect a real layout).

**Verifiable acceptance criteria** (AC-05)
- [ ] Hovering "Measurement" shows a tooltip containing the name, description, and a layout summary naming panels, rulers, and grid — pure helper unit test asserts the composed text; UI uses `Response::on_hover_text`.
- [ ] Summary is generated by a pure, deterministic function (no UI/egui in domain) — test.
- [ ] Tooltip is built from cached profile data (no file I/O per frame) — review + NFR-10 note.
- [ ] Keyboard-focused menu items also expose the summary (accessibility).

---

## F606-08 — Animate profile transitions (200ms, reduced-motion aware)

**Objective:** Animate panel/toolbar transitions for ~200ms when a profile is
applied, and disable/shorten the animation when reduced motion is requested
(FR-20). This is a UI-layer concern only.

**Target file paths**
- `apps/rubric/src/ui/profile_applicator.rs` (start a transition instead of snapping)
- `apps/rubric/src/ui/app.rs` (drive the transition each frame; reduced-motion preference)
- `apps/rubric/src/domain/theme.rs` (`AppPrefs.reduced_motion: bool` if no existing preference)

**Blocking dependencies:** F606-03 (a real multi-facet apply to animate).

**Verifiable acceptance criteria** (FR-20)
- [ ] Applying a profile starts a 200ms transition; panels/toolbars interpolate rather than snap — test asserts the transition value is 0 at start and 1 after 200ms (drive a simulated clock, no sleeping).
- [ ] When reduced motion is enabled, the transition duration is 0 (immediate) — test.
- [ ] Rapid successive applies do not queue conflicting animations; the last profile wins and intermediate transitions are cancelled (AC-22) — test.
- [ ] No wall-clock `sleep` in tests (deterministic clock injection) — review.
- [ ] Animation has no effect on non-visual state (workspace/theme apply immediately).

---

## F606-09 — Persist the active profile and load it on startup

**Objective:** Replace the `get_active_profile`/`set_active_profile` TODO stubs
with real preference-backed persistence, apply the last-used profile (or
"Default") on startup, and make "Set Default" persist (FR-03, AC-10).

**Target file paths**
- `apps/rubric/src/data/profile_store.rs` (replace TODO stubs)
- `apps/rubric/src/ui/app.rs` (startup: apply active profile after prefs load)
- `apps/rubric/src/ui/profile_manager_dialog.rs` ("Set Default" must save prefs)
- `apps/rubric/src/ui/app_menu.rs` (apply + persist on selection — already saves prefs)

**Blocking dependencies:** F606-03 (apply must do something meaningful), F606-02 (Default must exist on disk).

**Verifiable acceptance criteria** (FR-03, AC-10)
- [ ] Startup applies the profile named in `AppPrefs.active_profile`; if it is empty/missing/corrupt, "Default" is applied (AC-19 path) — headless test.
- [ ] "Set Default" in Manage Profiles writes `AppPrefs.active_profile` and survives restart — test.
- [ ] Selecting a profile from the menu persists the active name — test.
- [ ] An unknown active-profile name falls back to Default and logs a warning rather than failing startup — test.

---

## Cross-ticket definition of done

- [ ] All new domain/data logic is pure, `serde`-testable, headless; new types have roundtrip tests.
- [ ] No local toolchain run; CI (fmt, clippy `-D warnings`, tests, snapshot, a11y, secret + personal-data scans) is the verification of record.
- [ ] `docs/profile-schema.md`, `CHANGELOG.md`, `PROGRESS.md`, `REQUIREMENTS_TRACEABILITY.md`, and `ROADMAP.md` updated with the CI run ID.
- [ ] No dead code introduced: every new function is reachable from `app.rs`/the menus, with a test that exercises the integration (guide §20).
- [ ] F-607 (`F-607-panel-docking.md`) and F-608 (`F-608-toolbar-customization.md`) consume F606-03's apply/capture hooks; toolbar/panel facets are not silently dropped.
