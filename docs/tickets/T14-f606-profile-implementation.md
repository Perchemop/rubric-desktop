# F-606 Implementation Tasks

## Status: IN PROGRESS

## Completed (existing code):
- [x] Profile model (domain) with schema version, UI layout, theme override
- [x] Predefined profiles (Default, Review, Measurement, Markup)
- [x] ProfileStore (persistence with CRUD, import, export)
- [x] Profile applicator (apply_profile)
- [x] Profile manager dialog (list, delete, rename, duplicate, export)
- [x] Save profile dialog
- [x] Auto-save profile dialog
- [x] Profile migration (v1->v2)

## Remaining:
- [ ] **Task 1**: Resolve schema version conflict (code=1, docs=1.2) - update docs/profile-schema.md
- [ ] **Task 2**: Add Import UI button to profile_manager_dialog.rs
- [ ] **Task 3**: Wire auto-save to app close path in app.rs
- [ ] **Task 4**: Mark F-606 complete in ROADMAP.md, PROGRESS.md, tracking files
