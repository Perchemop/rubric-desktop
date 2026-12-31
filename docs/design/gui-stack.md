# Rubric GUI stack record (guide II.30.2)

Recorded: 2026-12-13, after PR #314 merge (v0.8.0 release-train step 2).

## Toolkit (resolved versions from `Cargo.lock`, not manifest ranges)

| Crate | Resolved | Role |
|---|---|---|
| egui | 0.37.0 | Immediate-mode UI toolkit (app builds against this) |
| eframe | 0.37.0 | Window shell / platform integration |
| ab_glyph | 0.2.33 | Glyph rasterizer (bumped from 0.2.32 for owned_ttf_parser 0.25.3 yank fix) |
| egui_kittest | 0.37.0 | AccessKit assertions + snapshot harness |
| hayro | 0.9.0 | PDF rendering + page-size probing (default feature `hayro`) |
| lopdf | 0.47.0 | PDF write/export (`export_pdf_to`, `export_page_to_pdf`, `export_all_pages_to_pdf`) |

Note: `egui 0.36.2` also appears in `Cargo.lock` as a transitive dependency of a
third-party crate; it is not the version the app compiles its UI against.

## Shell shape

Panel-based desktop shell, no docking framework dependency:

- `app_topbar.rs` — top bar (menu, profile, view controls)
- `app_left_panel.rs` / `app_pages.rs` — page rail
- `app_inspector.rs` — right Inspector (resizable 240–480 px)
- `app_bottom_panel.rs` / `app_quantities.rs` — bottom tabbed panel (incl. Quantities tab, persisted selection)
- `canvas.rs`, `canvas_draw.rs`, `canvas_geom.rs`, `canvas_hit.rs` — central canvas
- `app_status.rs` — status bar
- `panel_access_bar.rs` — panel access bar; dragging an entry starts a dock drag (F-607)

## Theme / tokens

Single theme module: `apps/rubric/src/ui/theme.rs` (declared `apps/rubric/src/ui/mod.rs:38`).
Raw colour constructors are confined to the theme module (34 `Color32::from_rgb`
occurrences, all in-module). The `a11y-contrast-tests` CI job asserts WCAG
contrast pairs on both themes.

## A11y / snapshot harness

AccessKit + `egui_kittest` tests live in `apps/rubric/src/ui/app.rs`
(`kittest_tests` module). CI runs them on Ubuntu (lavapipe software Vulkan,
`VK_ICD_FILENAMES=lvp_icd.json`) and Windows with `UPDATE_SNAPSHOTS=1` and a
3-attempt SIGSEGV quarantine retry.

## Policy

Per guide II.30.3: UX slices never bump the toolkit or a design crate; dependency
moves are their own green slice with re-reviewed rendered evidence. PDFium
remains an optional fallback to the hayro pipeline (corpus fidelity ≥95% per
ROADMAP v0.3-02 Phase 3, PR #74).
