# F-606 Implementation Tasks

## Status: COMPLETE

## Completed

### Pre-existing infrastructure
- [x] Profile model (domain) with schema version, UI layout, theme override
- [x] Predefined profiles (Default, Review, Measurement, Markup)
- [x] ProfileStore (persistence with CRUD, import, export)
- [x] Profile applicator (apply_profile)
- [x] Profile manager dialog (list, delete, rename, duplicate, export)
- [x] Save profile dialog
- [x] Auto-save profile dialog
- [x] Profile migration (v1 -> v2)

### Task 1: Resolve schema version conflict
- [x] `docs/profile-schema.md` updated to match implementation
  (`schema_version = 1`, camelCase tokens, theme override key, migration
  numbering aligned with code).

### Task 2: Import UI in profile manager
- [x] `profile_manager_dialog.rs`: "Import..." button wired to
  `ProfileStore.import_profile()`; "Set Default" button wired to
  `active_profile`.

### Task 3: Auto-save on close (F-606 FR-23)
- [x] `app.rs` `run_logic` close-request handler: saves the active profile on
  close when the auto-save preference is enabled; prompts on first close;
  the unsaved-project veto is preserved underneath.
- [x] `auto_save_profile.rs`: removed the dead `save_active_profile_on_close`
  placeholder stub (the real path lives in the `app.rs` close handler).

## Verification
- CI green on `main` (check, clippy, tests, snapshot, a11y, secret + personal
  data scans) — merged via PR #264 (commit 72d7932).