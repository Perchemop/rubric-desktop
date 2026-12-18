# REQUIREMENTS_TRACEABILITY

This tracks mapping from requirements to implementation (files, modules, tests). Keep updated as work progresses.

## High-level requirements
| ID | Requirement | Status | Trace |
|---|-----------|--------|------|
| R-G-001 | Rust only, free OSS | DONE | Cargo.toml deps MIT/Apache-2.0 |
| R-G-002 | Cross-platform (Linux/macOS/Windows) | DONE | eframe/egui, target-agnostic code |
| R-G-003 | Original branding (name, logo, icons, palette) | DONE | assets/logo.svg, assets/icons/*, assets/branding.md |
| R-G-004 | Fresh git repo; exclude external material | DONE | .gitignore, local repo |
| R-G-005 | Domain-first, testable headlessly | DONE | src/domain pure; tests in src + tests/ |
| R-G-006 | Build/test/clippy/fmt gates | DONE | scripts, CI skeleton, AGENTS.md |
| R-G-007 | Small vertical slices; docs updated | DONE | plan/traceability/progress/decisions/changelog |
| R-G-008 | No cloud/collaboration features | DONE | out of scope (noted in assumptions) |

## Domain model requirements (Slice 1)
| ID | Requirement | Status | Trace |
|---|-----------|--------|------|
| R-D-001 | Geometry: Pt, Rect, path length, area (shoelace), angle | DONE | src/domain/geom.rs + unit tests |
| R-D-002 | Units + scale (points-based; units_per_point) | DONE | src/domain/units.rs |
| R-D-003 | Markup types (Review/Shapes/Paths/Measure) | DONE | src/domain/markup.rs (23 kinds) |
| R-D-004 | Measurement computation (length/perimeter/area/angle/diam/radius/count) | DONE | markup.rs recompute_measurement |
| R-D-005 | Hit testing with tolerance | DONE | markup.rs hit_test + tests |
| R-D-006 | Document/Page model | DONE | src/domain/document.rs |
| R-D-007 | Project + ToolSet + Settings + History (undo/redo) | DONE | src/domain/project.rs |
| R-D-008 | JSON serialization roundtrip | DONE | serde derive; tests/domain_tests.rs |
| R-D-009 | Review status + comments | DONE | markup.rs + project.rs |

## UI requirements (Slice 1)
| ID | Requirement | Status | Trace |
|---|-----------|--------|------|
| R-U-001 | eframe app with panels (top/left/right/bottom/center) | DONE | src/ui/app.rs |
| R-U-002 | Tool palette (groups + Select) | DONE | src/ui/toolbar.rs |
| R-U-003 | Canvas (page, markups, selection, basic draw) | DONE | src/ui/canvas.rs |
| R-U-004 | Inspector (props, comments, measurements) | DONE | src/ui/inspector.rs |
| R-U-005 | Keyboard shortcuts (Ctrl+S/Z/Shift+Z/Del/Esc) | DONE | app.rs update loop |
| R-U-006 | Selection + move/translate | DONE | canvas interaction |
| R-U-007 | App icon + viewport title | DONE | main.rs + icons.rs |

## Persistence
| ID | Requirement | Status | Trace |
|---|-----------|--------|------|
| R-P-001 | Save/load .rubric.json | DONE | src/data/store.rs |
| R-P-002 | Pretty JSON, human-readable | DONE | serde_json::to_string_pretty |
| R-P-003 | App data dir resolution | DONE | directories crate |

## Phase 1 requirement set (spec-level)

Adopted 2026-10-19 from `docs/spec/README.md` (canonical feature inventory, F-1xx…F-7xx).
Each row maps a spec area to its feature IDs and the planned modules.

| ID | Requirement | Spec IDs | Planned modules | Status |
|---|-----------|----------|-----------------|--------|
| R-S-001 | Markup tools: highlight, text markups, note, text, callout, shapes, cloud, polyline/polygon, line/arrow, ink, stamps | F-101–F-111 | src/domain/markup.rs, src/ui/toolbar.rs, src/ui/canvas.rs | DONE — note popover (F-103) landed 2026-10-30 |
| R-S-002 | Drag-to-draw with live preview (bounds/segment/path/angle/ink) | F-112 | src/ui/canvas.rs (DrawState) | DONE |
| R-S-003 | Selection editing: select/move/delete, copy properties, z-order | F-113–F-115 | src/domain/action.rs, src/domain/document.rs, src/domain/markup.rs, src/ui/menu.rs, src/ui/app.rs | DONE — copy/paste visual style and page-scoped z-order landed 2026-10-26 (`z_order_stays_within_the_page_and_stops_at_edges`, `apply_style_to_skips_locked_and_missing_markups`) |
| R-S-004 | Layer visibility and lock | F-116 | src/domain/project.rs (ToolSet → Layer), src/ui/inspector.rs | DONE |
| R-S-005 | Measurements: length, perimeter, area, angle, diameter, radius, count | F-201–F-206 | src/domain/units.rs, src/domain/markup.rs | DONE |
| R-S-005a | Scale prompt on first measure of an unscaled page (v0.8.4 spec R1-R5, gap #14): `Settings::prompt_scale_on_measure` (per-project, serde default true), unscaled-page check in the measure gesture paths, "Measure without scale" acknowledgement + "Don't ask again for this project" in the existing calibration dialog | F-201, F-207 | src/domain/project.rs (Settings), src/ui/canvas.rs, src/ui/app.rs (draw_calibration_dialog) | DONE — v0.8.4 P1, PR #352; spec docs/specs/v0.8.4-release.spec.md |
| R-S-005b | Measurement input quality (v0.8.5 spec R1-R3, gap #13 steps 2-3): Shift constrains Segment measure drafts (Length/Diameter/Radius) to the 0°/45°/90° octant family via the shared `constrain_segment_to_angle` helper; `measure_snap_target` locks measure endpoints (Segment endpoints, new Path vertices, Angle clicks) to committed markup vertices on the same page within `SNAP_RADIUS_PX` (8 logical px), snap wins over ortho, ring marker painted at the target; Line/Arrow/Polygon/Polyline draw tools unchanged | F-201–F-203, F-205 | src/ui/canvas.rs (constrain_segment_to_angle, measure_snap_target, draw arms), src/ui/canvas_draw.rs (draw_snap_ring) | DONE — v0.8.5 P1, PR #359; spec docs/specs/v0.8.5-release.spec.md |
| R-S-005c | Image stamps (v0.8.6 spec R1-R3, gap #12 steps 3-4): Stamp tool gains Image stamp variant; Inspector shows "Load image..." button (AccessKit-labelled, opens native file picker for .png/.svg); images validated and stored as data URLs; canvas renders at default 72×72 pt; Select tool shows four corner handles + center move handle; corner drag preserves aspect ratio by default, Shift+drag unlocks aspect; serialisation round-trip preserved; both "Load image..." buttons AccessKit-labelled; kittests: load-and-place, aspect-locked resize, Shift-unlocked resize, serialisation round-trip, regression for custom text + %DATE% stamps | F-111 (stamps), F-2xx (measurement draft UX patterns reused) | src/domain/markup_stamp.rs (StampPreset::Image, StampContent::Image), src/ui/inspector.rs (picker + Load image button), src/ui/canvas.rs (render + hit-test + handles), src/ui/canvas_draw.rs (handle drawing), src/domain/markup.rs (resize_bounds aspect logic), tests (kittests in app.rs) | DONE — v0.8.6 P1+P2+P3; spec docs/specs/v0.8.6-release.spec.md |
| R-S-006 | Calibration and units: scale presets, custom ratio, unit selection | F-207, F-208 | src/domain/units.rs, src/domain/document.rs, src/ui/inspector.rs | DONE |
| R-S-007 | Measurement labels on canvas + precision/format preferences | F-209 | src/ui/canvas.rs, src/ui/inspector.rs | DONE |
| R-S-008 | Review workflow: statuses (Open/In review/Approved/Rejected), comments, author/subject | F-301–F-303 | src/domain/markup.rs (ReviewStatus, remapped 2026-10-19), src/domain/project.rs | DONE |
| R-S-009 | Summary report (markups by status/author/subject, exportable) | F-304 | src/domain/report.rs (new), src/data/export.rs (new), src/ui/app.rs | DONE |
| R-S-010 | Status colours and legend | F-305 | src/ui/inspector.rs (Status legend + swatches), src/domain/markup.rs (`ReviewStatus::color()`), src/ui/canvas.rs (status dots) | DONE |
| R-S-011 | Canvas navigation: zoom, pan, page navigation, thumbnails | F-401–F-404 | src/ui/app.rs, src/ui/canvas.rs, src/ui/pages.rs, src/domain/thumbs.rs, src/domain/view.rs | DONE (F-404 thumbnails 2026-10-23; F-401 wheel zoom + 50/100/200 % presets 2026-10-28) |
| R-S-012 | Grid, snap, rulers | F-405, F-406 | src/domain/grid.rs, src/ui/canvas.rs, src/ui/app.rs (View menu) | DONE |
| R-S-013 | Persistence: `.rubric.json` sidecar, autosave, recent files, native dialogs, schema version | F-501–F-503, F-506, F-507 | src/data/store.rs, src/ui/app.rs | DONE — autosave loop + `schema_version` guard landed 2026-10-26 (`autosave_due_respects_the_interval_and_clamps_tiny_values`, `load_project_refuses_a_newer_schema_version`) |
| R-S-014 | PDF import and page rendering | F-504 | src/data/pdf.rs (new), src/ui/canvas.rs | DONE |
| R-S-015 | Export (rendered image) and print | F-505 | src/data/export.rs (new), src/data/render.rs (new), src/data/print.rs (new), src/ui/app.rs | DONE |
| R-S-016 | UX polish: shortcuts, dark theme, context menus, undo/redo, accessibility | F-601–F-605 | src/ui/app.rs, src/ui/theme.rs, src/domain/project.rs, src/domain/theme.rs, src/data/prefs.rs, src/domain/a11y.rs | DONE — accessibility (F-605) landed 2026-10-30 (`shipped_palettes_meet_wcag_contrast`) |
| R-S-017 | Packaging: Linux AppImage, macOS DMG, Windows MSI, CI release artifacts | F-701–F-704 | .github/workflows/release.yml, .github/workflows/package.yml, packaging/wix/, docs/pdfium.md | DONE |
| R-S-018 | Bates numbering: configurable prefix/suffix/start/padding, placement, page range, canvas overlay preview, stamped export & print (non-destructive overlay) | F-801–F-805 | src/domain/bates.rs (new), src/data/render.rs, src/data/print.rs, src/data/pdf.rs, src/ui/canvas.rs, src/ui/inspector.rs | DONE — v0.6 slices complete; tests `bates_*` + `export_all_pages_to_pdf_stamps_bates_on_every_in_range_page`; CI green on the Bates PRs (2026-11-05) |

## Feature requirements

Legacy IDs F-00x predate the spec; group rows F-1xx…F-7xx reference `docs/spec/README.md` (2026-10-19). Draft specs appended for visibility are marked `DOCS ONLY` and do not change accepted feature totals or readiness counts.

| ID | Feature | Target in Rubric | Status | Notes |
|---|--------|----------------|--------|-------|
| F-001 | Markups (highlights, lines, shapes, text, callouts, stamps) | MarkupKind + Geometry | DONE (core) | expand tool set over time |
| F-002 | Measurements (length/perimeter/area/angle/count) | Measurement + recompute | DONE | add diameter/radius UI polish |
| F-003 | Review workflow (statuses, comments, subjects) | ReviewStatus, Comment | DONE | spec status set Open/In review/Approved/Rejected landed (F-301, 2026-10-19) |
| F-004 | Layers/Toolsets | ToolSet + Layer field | DONE | visibility/lock + rename/reorder landed 2026-10-28 (layer-major paint order, default layer pinned) |
| F-005 | Scale/calibration | Page.scale + units | DONE | inspector UI editor landed (Phase 3) |
| F-006 | Page navigation/thumbnails | Document.pages | DONE | thumbnails sidebar + page jump UI (pages.rs) landed 2026-10-23 |
| F-007 | Non-destructive markup (sidecar) | .rubric.json separate | DONE | PDF embedding later optional |
| F-1xx | Markups/tools + selection/edit (spec) | MarkupKind, Geometry, ToolSet → Layer | DONE | docs/spec/README.md F-101–F-116; R-S-001–R-S-004; drag/multi-point/ink, text+callout editing (F-104/F-105), stamp library (F-111), copy properties (F-114), z-order (F-115) landed 2026-10-19/20/26; note popover (F-103) landed 2026-10-30 |
| F-2xx | Measurements + scale/calibration (spec) | Measurement, Page.scale, units | DONE | docs/spec/README.md F-201–F-209; R-S-005–R-S-007 all DONE |
| F-3xx | Review workflow (spec) | ReviewStatus, Comment, author/subject | DONE | docs/spec/README.md F-301–F-305; R-S-008–R-S-010; F-301/F-305 landed 2026-10-19, F-304 report export UI landed 2026-10-21 |
| F-4xx | Navigation/pages (spec) | Document.pages, UiState camera | DONE | docs/spec/README.md F-401–F-406; R-S-011–R-S-012; F-404 (thumbnails), F-405 (grid + snap) and F-406 (rulers) done 2026-10-23; F-401 zoom presets done 2026-10-28 |
| F-5xx | Persistence/I/O (spec) | .rubric.json store, PDF import, export/print | DONE | docs/spec/README.md F-501–F-507; R-S-013–R-S-015; native dialogs + recent files landed 2026-10-20; PDF import landed 2026-10-21; report export landed 2026-10-21; image export + print landed 2026-10-21; autosave + schema version landed 2026-10-26 |
| F-6xx | UI/UX polish (spec) | shortcuts, theme, history | DONE | docs/spec/README.md F-601–F-605; R-S-016; F-601 (per-tool keys), F-602 (dark theme), F-603 (context menus) done 2026-10-23; F-605 (accessibility) done 2026-10-30 |
| F-606 | Profile/Workspace System (draft spec) | planned: `Profile`, `UiLayout`, `ProfileStore`, migrations, predefined profiles, Profiles UI, auto-save | DOCS ONLY | docs/spec/profile-workspace-system.spec.md; docs/profile-schema.md; docs/user-guide/profiles.md. Spec is `Draft — Pending Review`; no implementation or CI evidence; unresolved schema-version, key-naming and theme-key conflicts; excluded from the accepted F-6xx group and 57-ID readiness totals. |
| F-608 | Toolbar Customization Dialog (spec approved 2026-12-03) | 4-pane live-preview dialog, 70-command registry, Quick Access (5-12 tools), fixed Properties Toolbar, toolbar lock (global + per-custom override), profile persistence | IMPLEMENTED — CI pending | docs/spec/toolbar-customization.spec.md; domain/commands.rs (70 commands), domain/toolbar.rs, ui/toolbar_runtime.rs (default toolbars + rendering + lock), ui/toolbar_customize_dialog.rs (registry-driven dialog), ui/app.rs execute_toolbar_command (full id→action mapping), ui/profile_applicator.rs + data/profile_store.rs (layout roundtrip incl. quick access/properties/lock overrides), domain/predefined_profiles.rs (4 workflow toolbar configs); headless tests: predefined-profile registry-id regression, quick-access bounds, default toolbars, roundtrip, lock overrides, profile-apply restore, command mapping |
| F-7xx | Packaging (spec) | CI release build, installers | DONE | docs/spec/README.md F-701–F-704; R-S-017; release.yml + package.yml done 2026-10-23 (installers unsigned — see docs/assumptions-and-questions Q-PACK-1) |
| F-8xx | Bates numbering (spec) | Sequential page stamping overlay | DONE | docs/spec/README.md F-801–F-805; R-S-018; research `docs/research/bates-numbering.md`; config/placement/range + canvas overlay + PDF/page-image/print stamps shipped (PRs of 2026-11-05) |
| R-C-* | Community/security/ops readiness (operating guide Part II — not product-spec scope) | — | DONE (initial wave) | see "Community, security and operating-hygiene requirements" below |

## v0.2 requirements (reviewer/auditor milestone)

| ID | Requirement | Status | Trace |
|---|-----------|--------|-------|
| R-V02-01 | Markups List: snapshot from project/document; filters (status/author/subject/kind/page/layer/search); stable sorts; grouping | DONE | `src/domain/markup_list.rs`; `src/ui/markups_list.rs`; `tests/domain_tests.rs::markup_list_filter_and_sort_from_document`; `docs/tasks/v0.2-01-markup-list-domain.md`; `docs/tasks/v0.2-02-markups-list-ui.md`; PR #34; implementation CI run `40308480821` |
| R-V02-02 | Status workflow audit metadata: reusable style presets (capture/apply + library) and project diff with added/removed/changed by stable id | DONE | `src/domain/style_preset.rs`, `src/domain/diff.rs`; `tests/domain_tests.rs::{diff_documents_reports_add_remove_change,style_preset_apply_and_roundtrip}`; `docs/specs/v0.8.2-release.spec.md` slices P1–P4 (spec PR #333); PR #334 (dialog skeleton), PR #335 (diff rendering), PR #336 (`write_diff_csv`); CI `40304244261`; diff-CSV dialog wiring (v0.8.3 P1, `docs/specs/v0.8.3-release.spec.md` slice P1, PR #342) closes the "library API only" residual from the v0.8.2 entry |

## Gaps / exclusions
- Canonical inventory: `docs/spec/README.md` (57 F-IDs across F-1xx…F-7xx plus F-8xx Bates), adopted 2026-10-19; see Phase 1 requirement set above.
- PDF import — DONE 2026-10-21 (F-503); report/image export + print — DONE 2026-10-21 (F-505/F-506, F-504 printer dialog pending re-verify on CI artefacts)
- Open product residuals: none — all 57 spec feature IDs are implemented (see Roadmap).
- Community/security/ops: done as of 2026-10-24 (R-C-001…R-C-012 below); ongoing duties (Dependabot triage, CodeQL findings triage) recorded in GOVERNANCE.md.

## Verification
- CI gate (the only execution environment for the Rust toolchain here):
  fmt `--check`, clippy `-D warnings`, full workspace tests, release build
  (`.github/workflows/ci.yml`). Contributor machines follow the same
  commands from `CONTRIBUTING.md` on unconstrained hardware.
- Security gate: `secrets`, `dependency-review`, `cargo-deny`, `sbom`,
  `codeql` (`.github/workflows/security.yml`).
- Packaging: `release.yml` (tag builds + GitHub Release publishing) and
  `package.yml` (AppImage/DMG/MSI).

## Community, security and operating-hygiene requirements (guide Part II)
Adopted 2026-10-24 from the operating guide's opensource.guide alignment
(Part II §16–§25). These are process/ops requirements, not product features:
they do not change the 52-product-feature readiness numerator. Ongoing-duty
items stay marked LIVE and are re-verified per release (§2.5-style check).

| ID | Requirement | Status | Trace |
|---|-----------|--------|------|
| R-C-001 | CODE_OF_CONDUCT.md present, original, with enforcement + report path | DONE | CODE_OF_CONDUCT.md |
| R-C-002 | SECURITY.md: private reporting, scope, threat model, incident response | DONE | SECURITY.md; private vulnerability reporting enabled (repo settings, 2026-10-24) |
| R-C-003 | ACCESSIBILITY.md: standard, priorities, limits, report path; a11y issue template + labels | DONE | ACCESSIBILITY.md; .github/ISSUE_TEMPLATE/accessibility_report.yml; labels `a11y`, `accessibility` |
| R-C-004 | Vision/roadmap published; scope-creep anchor | DONE | VISION.md; ROADMAP.md |
| R-C-005 | Governance recorded: decision model, roles, tiebreaker, agent least-privilege, org/bus-factor trigger | DONE | GOVERNANCE.md |
| R-C-006 | Contributor recognition + org backup-admin note | DONE | CONTRIBUTORS.md; GOVERNANCE.md |
| R-C-007 | Issue/PR templates incl. a11y checklist for UI changes | DONE | .github/ISSUE_TEMPLATE/*.yml, config.yml; .github/PULL_REQUEST_TEMPLATE.md |
| R-C-008 | CONTRIBUTING covers bug/feature/setup/local-test commands, response expectations | DONE | CONTRIBUTING.md |
| R-C-009 | CI secret scanning (push protection + in-CI pattern scan) | DONE | repo settings (push protection on, 2026-10-24); scripts/scan-secrets.sh; security.yml `secrets` job |
| R-C-010 | Dependency licence classes + SBOM in CI | DONE/LIVE | deny.toml; security.yml cargo-deny + sbom jobs; ATTRIBUTION.md policy section |
| R-C-011 | SAST/SCA: CodeQL on schedule+main; Dependabot versions; dependency-review on PRs; branch protection, required check, security updates | DONE/LIVE | security.yml; .github/dependabot.yml; repo settings (branch protection + Dependabot security updates enabled 2026-10-24) |
| R-C-012 | Launch/name/metrics hygiene: name-conflict check recorded, one home URL, metrics statement | DONE | docs/assumptions-and-questions.md Q28; README links; docs/metrics.md |
| R-H8-01 | PDFium bundling issue: native library required at runtime | DONE | Installers (AppImage, .dmg, MSI, Windows portable zip) fetch + bundle the pinned PDFium and the packaging job fails rather than ship a PDF-less installer; the four plain `rubric-<os>-<arch>.zip` release assets intentionally do not bundle it (user-supplied, see `docs/pdfium.md`); hayro (v0.3-02) provides a pure-Rust build with no native library |
| R-H8-02 | hayro page-size probing: use hayro-syntax for pure-Rust PDF metadata | DONE | apps/rubric/src/data/pdf.rs::probe_pages_hayro (hayro-syntax v0.8, PR #66 merged) |
| R-H8-03 | hayro rendering pipeline: render PDF pages to PNG via hayro | DONE | apps/rubric/src/data/pdf.rs::render_page_hayro; PR #67 merged (CI run 41253522725) |
| R-H8-04 | Corpus fidelity validation: ≥95% pixel match vs PDFium baseline | DONE | `apps/rubric/tests/corpus_fidelity.rs` (hayro-gated); PR #74 merged |

Verification evidence for the settings rows: GitHub API read-outs recorded in
`PROGRESS.md` (2026-10-24).
