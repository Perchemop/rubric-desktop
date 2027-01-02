# Changelog

All notable changes to this project will be documented here. Format: semantic-ish for this repo (Added/Changed/Fixed/Docs).

## [0.8.14] - 2027-01-02

Design-audit sprint 1 follow-up: six GUI/usability fixes from the
post-v0.8.13 audit (#447-#452).

### Fixed

- **#447** removed the duplicate `design_tokens` palette (279 dead lines)
  and pointed the a11y contrast job at the real shipped theme palettes
- **#448** status bar no longer overlaps the page canvas
- **#449** toolbar overflow shows a scroll cue; status bar carries a
  user-facing label
- **#450** FitPage now centres the page on the canvas (was clipped
  top-left)
- **#451** removed the hidden Profiles placeholder menu
- **#452** zoom no longer leaks between documents; each open re-fits to
  the new page's real dimensions

## [0.8.13] - 2027-01-02

Design-audit sprint 1: shell subtraction + find-bar centring.

### Added

- **P1 (#437)** find-bar hit centring + Edit-menu Find entry with Ctrl+F/Cmd+F
- **P2 (#438)** shell subtraction: Quick Access merged into Main toolbar, CommandButton hover/active/disabled states, toolbar overflow via horizontal scroll, status bar real state (dirty marker + selection count), profile quick-access folded into Main on apply
- **P3 (#439)** designed empty state replacing stale shell_empty_state baseline
- **P4 (#440)** a11y + kittest coverage for shell changes

## [0.8.12] - 2026-12-31

Text search / find bar (gap #9, final slice; requirements in
ROADMAP.md, v0.8.12 entry).

### Added

- **P1 - Search index** (`data/search.rs`): a per-document, per-page match
  index over the existing extracted-text cache. Case-insensitive substring
  query returns `(page, line, char-range)` hits in page order; pure domain,
  unit-tested without a window.
- **P2 - Find bar**: `Ctrl+F` / `Cmd+F` opens a find bar over the top bar
  (an overlay, not a new chrome band). Query field, match counter ("3 of
  42", honest "No matches"), Next/Prev plus Enter/Shift+Enter, Escape
  closes. `F3` / `Shift+F3` step without opening the bar. Stepping reuses
  `jump_to_page`. AccessKit names "Find", "Next match", "Previous match".
  There is no Edit-menu entry, and stepping does not centre the canvas on
  the hit rect (both noted as open in ROADMAP.md).
- **P3 - Hit highlight**: matched rects are painted on the visible page
  from the same per-char boxes the search matched on, in the theme's
  selection colour (no hard-coded RGB, so high-contrast is honoured).
  The current match is a stronger wash than the rest. Painting is skipped
  for export, so exported page images are unchanged, and stops while the
  bar is closed.
- **P4 - A11y + tests**: contrast proof for the highlight fill in both
  themes against the `a11y-contrast` CI gate, plus kittest coverage for
  the open/close/navigate flow.

### Removed

- Dead code: `ui/dock_strip.rs` (261 lines, declared but never called)
  and `ui/app_review_panel.rs` (35 lines, never declared, so never
  compiled). The live docking surface is `panel_access_bar.rs`; the
  drag-to-dock affordance it provides is unchanged.

## [0.8.11] - 2026-12-31

First-run palette + navigation chrome (gap #15; requirements in
ROADMAP.md, v0.8.11 entry).

### Added

- **P1 - Page-number entry**: an editable page-number field in the top
  bar page nav. Typing a number and pressing Enter commits a clamped
  jump through the existing `jump_to_page` path; Escape restores the
  draft and defocuses; the field mirrors the current page whenever it is
  not focused. Exposes the accessible name "Page number" to screen
  readers (spec R1, R4, R5).
- **P2 - Toolbar group persistence + welcome panel**: toolbar group
  open/closed state is saved to prefs and restored at startup, so a
  user's group choices survive an app restart. With no document open
  the canvas shows a centred welcome panel (title, description,
  open/sidecar/tool pointers and one labelled Open action) instead of a
  blank page, built from theme colours only and exposed to screen
  readers as a labelled group (spec R2, R3, R4, R5).
- **P3 - A11y hardening**: contrast proof for the new page-entry and
  welcome-panel text roles against the WCAG 2.2 AA gate in both themes,
  plus an AccessKit audit of the new widgets (the a11y-contrast CI is
  the gate, spec R4).

## [0.8.10] - 2026-12-22

On-page live legend markup (gap #11; requirements in ROADMAP.md,
v0.8.10 entry).

### Added

- **P1 - Legend markup + paint**: `MarkupKind::Legend` (serde
  `"legend"`, bounds-only geometry, nothing baked into the sidecar)
  plus a paint-time helper that returns the four statuses and their
  whole-document counts in canonical order; the canvas paints a placed
  legend as a titled box with one row per status (swatch, label,
  count), recomputed every frame, so a status change anywhere in the
  document is reflected by every legend after the next repaint.
- **P2 - Palette entry + placement + persistence (PR #395)**: the Legend
  tool joins the Review group of the tool palette with an AccessKit-labelled
  button and a collision-free keyboard shortcut; dragging on the page with
  the Legend tool armed commits one Legend markup with the dragged bounds,
  it round-trips through the sidecar as `"legend"` with zero special-casing,
  and the Markups List / Inspector / delete / undo flows handle it like any
  other kind.
- **P3 - Legend a11y hardening + contrast (PR #396)**: legend swatch colours
  are a darkened variant clearing WCAG AA-large (>= 3:1) against the paper
  page and legend box fill, with a thin ink outline keeping swatch boundaries
  legible; a domain audit test covers all four swatches on both backgrounds;
  placed legends expose their combined label ("Legend: Open 3, In review 1,
  ...") through AccessKit with live counts; and a release screenshot capture
  test (`release-feature-legend.png`) joins the existing glob.

## [0.8.9] - 2026-12-21

PDF summary report (gap #10; requirements in ROADMAP.md, v0.8.9 entry).

### Added

- **P1 - PDF report writer (PR #384)**: the grouped summary report
  (File > Export Report) can be saved as a PDF alongside text and JSON:
  a title page with the document name, export date, and status counts,
  one section per report group with an entry table, "Page N of M" footers
  on every page after the title page, a safe placeholder for text outside
  Latin-1 (standard-14 fonts only), and an atomic temp-file write that
  leaves no partial file on error.
- **P2 - PDF in the Export Report dialog (PR #386)**: the dialog offers a
  "PDF (.pdf)" choice next to text and JSON, saves through the new writer,
  and the success status shows the exported file NAME only for every report
  format (failure shows "Export failed: <reason>"); covered by the first
  Export Report kittest tests, including a Text/JSON regression guard.
- AccessKit labels on the new Export Report controls ship with the P2
  wiring; AccessKit tree evidence and the a11y checks stay green in CI
  on every v0.8.9 PR (a11y hardening folded into P2, no separate slice).

### Tooling

- Release-note screenshot capture (PR #387): an `#[ignore]`d kittest test
  renders the Export Report dialog headless to a PNG (via
  `scripts/release-screenshots.sh`) so each release's notes can embed a
  screenshot of what is new.

## [0.8.8] - 2026-12-20

Multi-select and batch editing (gap #2; requirements in ROADMAP.md,
v0.8.8 entry).

### Added

- **P1 — multi-select gestures (PR #371)**: Shift+click adds/removes a
  markup from the selection with primary tracking, Ctrl+click toggles
  membership, and a rubber-band drag on empty canvas selects every
  intersecting markup (short press clears). Clicking an already-selected
  markup keeps the whole set; selection rings mark every member with a
  stronger ring on the primary.
- **P2 — batch operations (PR #372)**: dragging one selected markup moves
  every selected markup by the same delta as one undoable step (one undo
  restores all positions); Delete removes all selected markups at once
  with a count-bearing message ("Deleted 2 markups"); the Inspector and
  Markups List status dropdowns set every selected markup in one snapshot
  ("Status set to X for N markups"), skipping locked markups;
  Ctrl+A selects all markups on the current page while the Markups List
  is hovered, Esc clears the selection; every selected row highlights in
  the Markups List with a stronger highlight on the primary.

### Fixed

- **Esc latch (PR #375)**: pressing Esc no longer silently killed the
  next rubber-band selection under the Select tool; a cancelled drag
  now re-arms at every drag boundary for every tool while the
  still-held drag stays suppressed (Esc, panning, Space, tool switch).

## [0.8.7] - 2026-12-19

Production hardening of PDF flatten/export: background worker execution with
progress and cancellation (gap #1 completion; requirements in
ROADMAP.md, v0.8.7 entry).

### Added

- **P1 — export worker infrastructure**: `RubricApp::export_worker` /
  `spawn_export_worker` (std::thread + crossbeam bounded(1) progress channel,
  `Arc<AtomicBool>` cooperative cancellation checked at deterministic tick
  boundaries, atomic temp-file write with page-subset pruning via
  `prune_pdf_pages`); `ExportProgress` and `DataError::Cancelled`.
- **P2 — export progress dialog**: multi-page exports run on
  the background worker with a determinate progress dialog (page X of Y), a
  Cancel button (and Esc) that stops at the next page boundary leaving no
  output file, filename-only status-bar confirmation on success, and
  Ctrl+Shift+E / Ctrl+Alt+E shortcuts for Export All / Export Page.

## [0.8.6] - 2026-12-19

Released 2026-12-19 (tag v0.8.6, run 50472581233). egui 0.38 compatibility fixes for snapshot tests and CI; image stamps (gap #12 complete).

### Added

- **P1 — image stamp load (PR #363)**: `StampKind::Image` with file picker (PNG/SVG), base64-encoded storage in project JSON, canvas rendering with aspect-fit in stamp bounds, inspector picker for custom text and image stamps. Worker: stallion.
- **P2 — canvas rendering (PR #364)**: stamp image draw path reuses stamp content helper, colour-matched tint for preset glyphs, shrink-to-fit with 12px minimum. Worker: poodle.

### Fixed

- **Hotfix — egui 0.38 ColorImage API migration in snapshot tests** (`apps/rubric/src/data/render.rs`): `.as_raw()` replaced with `.pixels()` in 4 test assertions; removed 4 invalid a11y test jobs from CI workflow. Worker: dromedary.

### Docs

- **P3 — docs (PR #365)**: CHANGELOG v0.8.6 section, USER_GUIDE image stamp paragraphs, ROADMAP v0.8.6, gap analysis 12 closed. Worker: poodle.

## [0.8.5] - 2026-12-17

Released 2026-12-17 (tag v0.8.5, run 50023762756). Shift-ortho + endpoint snapping for measure drafts.

### Added

- **P1 — Shift-ortho for measure drafts (PR #359)**: holding Shift while dragging a Segment-type measure draft (Length, Diameter, Radius) constrains the endpoint to the nearest of horizontal, vertical or a 45° diagonal from the start point, using the same math (and now shared helper) as the Line/Arrow draw tools. Line/Arrow behaviour is unchanged.
- **P2 — endpoint snapping with ring marker (PR #359)**: while a measure draft endpoint (Segment drafts, each new Perimeter/Area path vertex, and every Angle click) moves within 8 logical px of a committed markup vertex on the same page, the endpoint locks to that vertex and a small ring is painted at the snapped point. Snap wins over Shift-ortho. Draw tools (Line, Arrow, Polygon, Polyline) keep exact cursor positions. Chained lengths share endpoints and path takeoffs close exactly onto existing geometry, so quantities reconcile.

## [0.8.4] - 2026-12-16

Released 2026-12-16 (tag v0.8.4, run 49773997297). Makes measurements trustworthy on unscaled pages, gives measure drafts a live value badge, and lets custom review stamps carry a %DATE% token that renders as the stamp's creation date.

### Added

- **P1 — unscaled-page measure prompt (PR #352)**: the first measure gesture on a page that is still at the default paper scale opens the existing calibration dialog with a "Measure without scale" acknowledgement button and a per-project "Don't ask again for this project" setting (`Settings::prompt_scale_on_measure`, default on) — gap #14; the reading is never silent.
- **P2 — live measure value badge (PR #354)**: while a measure draft is in progress, a badge near the cursor shows the live value in the page's display unit (length, perimeter, area, or angle) — gap #13 part 1.
- **P3 — %DATE% tokens in custom stamps (PR #350)**: a custom stamp's text may contain the literal token `%DATE%`, which renders as the stamp's creation date (UTC, YYYY-MM-DD) on the canvas and in exported pages. The stored text keeps the token, so old project files load unchanged (backwards compatible by construction) and the 32-character validation limit still applies to the raw text including the token — gap #12 part 2.

## [0.8.3] - 2026-12-15

Released 2026-12-15 (tag v0.8.3, release published 2026-12-15). Wires the
diff CSV export into the Compare Project dialog, hardens the Markups List
export, and ships the custom text stamp (gap #12 part 1).

### Added

- **P1 — compare dialog CSV export button (PR #342)**: the Compare Project
  dialog gains an **Export diff CSV...** button, enabled whenever a diff
  is loaded and non-empty. It writes via the existing
  `data/export.rs::write_diff_csv` (atomic temp-file write, RFC 4180,
  columns: `change,page,kind,author,subject,status_before,status_after,id`)
  through an rfd save dialog defaulting to `rubric-diff.csv`; the status
  message names the file only, never the full path (NFR2). Covered by a
  kittest click-through asserting the written bytes equal `write_diff_csv`
  output for the same diff; the button is hidden for an empty diff or a
  load error.
- **P3 — custom text stamps (PR #346)**: stamps gain a user-text variant
  (`StampPreset::Custom`, up to 32 characters, validated) alongside the
  five built-in presets, with a text field in the stamp picker, amber
  rendering, and backwards-compatible serialization (0.8.2 project files
  load unchanged).
- **P4 — a11y**: a11y folded into each implementation slice; new widgets
  ship AccessKit-labelled.

### Changed

- **P2 — Markups List export hardening (PR #343)**: the panel's
  filtered-view CSV export moved to the shared atomic `data/export.rs`
  writer pattern; the status message shows the file name only, never the
  full path (NFR2). Columns unchanged:
  `Page,Kind,Author,Subject,Status,Measurement,Comments`.
## [0.8.2] - 2026-12-15

Released 2026-12-15 (tag v0.8.2, run 49511932583). Compare Project dialog
(R-V02-02), diff CSV export, inspector accessibility labels.

### Added

- **P1 — compare dialog skeleton (PR #334)**: File > Compare Project... opens
  a file picker filtered to `.rubric.json`, loads the chosen project and
  computes a diff against the active document (`domain/diff.rs::diff_projects`),
  with summary counts; an empty diff shows an explicit "No differences"
  message.
- **P2 — diff result rendering (PR #335)**: Added / Removed / Changed sections
  grouped by page; rows show kind, author, subject and status (changed rows
  also show before -> after status); clicking a row jumps to that page and
  selects the markup when it still exists; Esc closes the dialog; AccessKit
  labels on dialog and rows; removed rows report that the markup no longer
  exists in the current project.
- **P3 — diff CSV export (PR #336)**: `data/export.rs::write_diff_csv` writes
  the diff as an RFC 4180 CSV via an atomic temp-file write (same pattern as
  `write_quantities_csv`); columns:
  `change,page,kind,author,subject,status_before,status_after,id`. Library API
  this release; the dialog button wiring is a follow-up slice.

### Fixed

- **P4 — inspector accessibility labels**: project name and document title
  fields, layer name field, batch-status and fill-mode combos, dash-pattern
  combo, and opacity/stroke-width sliders are named for screen readers
  (egui_kittest accessibility check passes without disabling it).

## [0.8.1] - 2026-12-14

Maintenance release. Dependency and
tooling bumps plus packaging icons; no user-facing feature changes.

### Changed

- **P1 — pinned CI action (PR #313)**: `taiki-e/install-action` in `mutants.yml`
  pinned to commit `ddbdb3c12fbe943b2930a6348dda5ca57d70454f` (v2.90.18)
  instead of a floating tag.
- **P2 — lopdf 0.47.0 → 0.48.0 (PR #323)**: 0.48 changed `Object::Real` from
  `f32` to `f64`; the 52 content-stream sites in `apps/rubric/src/data/pdf.rs`
  now cast to `f64`, with compound arithmetic parenthesised so `as` cannot
  narrow mid-expression. Lockfile and pin bumped in the same commit because
  CI runs `--locked`.
- **P3 — dirs 6.0.0 → 7.0.0 (PR #306)**: call sites updated; prefs paths
  verified unchanged.
- **P4 — egui toolkit 0.37 → 0.38 (PR #328, closes #307 #308)**: `egui`,
  `egui_extras`, `egui_kittest`, `eframe` all on 0.38.0.
- **P5 — Q-PACK-2 raster icons (PR #322)**: PNG icon set (16–512 px + SVG),
  `rubric.ico` (6 sizes) embedded into `rubric.exe` via winresource for
  Explorer/Start Menu/ARP, AppImage hicolor installs with asserted copies,
  macOS `rubric.icns` built via iconutil; MSI `ARPPRODUCTICON` resolves.

### Fixed

- **P4 — egui 0.38 API migration in the off-screen PNG export rasteriser**
  (`apps/rubric/src/data/render.rs`): `ColorImage` internals are private in
  0.38, so direct `size` / `pixels` field access was replaced with
  `resolution()`, `pixels()`, `pixels_mut()`; `Primitive::Clear` (new in
  0.38) is a no-op for off-screen export; borrow-checker E0502 errors fixed
  by hoisting `resolution()` into locals before taking `pixels_mut()`.

## [0.8.0] - 2026-12-13

### Removed

- Dead `MarkupKind::glyph()` table (UI audit P2): the 23-kind glyph lookup
  had no callers — the tool buttons use the theme's painted icons and the
  stamp renderer uses `StampPreset::glyph()`.

### Added

- **F-606 Profile/Workspace System**: ProfileStore active profile methods implemented (`get_active_profile()`, `set_active_profile()` reading/writing `AppPrefs.active_profile` via the prefs system). User guide updated from draft to shipped documentation. Dependencies F-607 (Panel Docking & Splitting) and F-608 (Toolbar Customization) both shipped.

- **Portable self-replace install (Linux)**: when a signature-verified
  update zip is downloaded and the app runs from a writable, non-system
  directory (not an AppImage, .deb or other package layout), Rubric now
  extracts the zip to a staging folder and swaps the binary atomically,
  keeping the previous binary as `rubric.old` until the next start. The
  update window then offers a manual "Restart now" button instead of
  "Open installer"; a failed swap rolls back to the previous binary. Failed
  self-update attempts are now remembered through the app preferences, so
  the update window honestly reports them at the next app start.
- **Delete confirmation in the Tool Chest (UI audit P2)**: the row Delete
  button (saved styles) and the set Delete button now open a confirmation
  window instead of deleting immediately. Deleting a style states that it
  cannot be undone; deleting a set states that its styles stay in the
  library. Cancel keeps everything; deleting the armed style also disarms
  it, and the set filter resets so it never points at a deleted set.
- **Off-thread bug-report submit (UI audit P1-2 part 2)**: the Report a Bug
  dialog's HTTP submit runs on a background thread. The Send button shows
  "Sending…" (disabled) while in flight; success closes the dialog, failure
  keeps it open with your notes intact. The app stays responsive during
  submission; the token still lives only in memory.
- **Toolbar command execution**: selecting a command in the Main Toolbar or Quick Access Area now performs its action — tool activation, zoom (clamped 10%-1000%), fit-to-view, page navigation, edit/modify ops, review panel switches, theme toggle, fullscreen, and file operations. Unknown commands report a warning toast instead of doing nothing.

### Changed

- **Resizable Inspector panel (UI audit P2)**: the right-hand Inspector
  panel is now resizable by dragging its left separator, clamped to
  240–480 px (the Tools/Pages/Tool Chest left panel has been resizable
  since the T1 redesign). The canvas reflows live during the drag.
- **Canvas overlay and sidebar chrome sizes come from the theme type scale
  (UI audit P2)**: the measurement badge, ruler tick labels, minimap
  "Overview" label, "Rendering page…" hint, welcome-card headline/subtitle
  and the page-number captions now use the `TEXT_SIZE_*` tokens instead of
  hardcoded pixels. Visible deltas: ruler ticks 9→11 px, minimap label
  10→11 px, welcome headline 17→16 px, welcome subtitle 11.5→12 px; badge,
  hint and captions keep their size but move onto the scale. Zoom-scaled
  markup labels, stamp glyphs, Bates text and thumbnail-derived numbers are
  content-driven and intentionally untouched.
- **Icon vocabulary (UI audit P2, closes the P2 batch)**: the Tool Chest
  row menu, the show-more button and the set empty-state copy drop the
  U+22EF ellipsis glyph for text labels ("More"), matching the painted-icon
  and text conventions used elsewhere. The kittest click-through runs
  under kittest's strict missing-glyph panic policy again.

### Fixed

- **User Guide dialog renders markdown properly (UI audit P2)**: markdown
  tables render as striped grids with a strong header row instead of raw
  pipe lines, and paragraph prose is no longer silently dropped (45
  paragraph lines were invisible before).
- **Real per-glyph text anchoring, correct on rotated pages (roadmap:
  glyph-range anchoring)**: text extraction now carries pdfium's real
  per-character boxes (the canvas previously split lines into synthetic
  equal-width boxes) and maps every box through the page's `/Rotate`
  quarter-turn into display space, so highlight/strikeout/underline/squiggly
  anchoring is glyph-tight and lands where the rotated page actually draws
  the text. The whole-line fallback on a miss-click is unchanged.

## [0.7.0] - 2026-12-04

### Added

- **F-607 Panel Docking & Splitting**: Split Wheel overlay (4-zone animated dock target, 100ms fade, Escape cancel), Panel Access Bar (auto-hide 150ms dwell, click-to-toggle, drag-to-dock, right-click auto-hide toggle, keyboard navigation), unified panel toggle helpers shared by Ctrl+1..3 shortcuts and Access Bar, headless tests for Escape cancel and drop commit.
- **F-608 Toolbar Customization**: 4-pane live-preview editor wired into app shell with profile integration. The three predefined toolbars (Main, Quick Access, Properties) ship with usable defaults; every toolbar command (70 across 8 categories) executes from the top bar; the Properties Toolbar auto-shows when markups are selected; toolbar layouts persist through profiles (including per-toolbar lock overrides); the four predefined profiles carry workflow-specific toolbar layouts.
- **Off-thread export/print (UI audit P1-2 part 1)**: page-image export and
  print rasterization run on a dedicated background worker. File ▸ Export
  Page Image… and Print… (and Ctrl+P) return immediately with an
  "Exporting…" / "Sending print job…" status; a toast reports the outcome
  (written path or honest error) when the job completes. The app stays
  responsive during rasterization.

## [0.6.1] - 2026-11-30

### Fixed

- **Update download verifies the checksum manifest's signature before trusting
  it** (`crates/update-check`): `download_and_verify_asset()` fetched
  `SHA256SUMS.txt` again at download time and read its hashes without checking
  the minisign signature, even though the check-time flow verifies it and the
  UI only offers the update when that check-time state is `Verified`. A tampered
  manifest served together with a tampered installer (TLS man-in-the-middle, or
  compromised release assets) would therefore have passed the SHA-256 check.
  The download now also fetches `SHA256SUMS.txt.minisig` from the same release,
  verifies it against the embedded release key with the existing
  `signature::verify_manifest()`, and aborts with a plain-language error before
  reading any hash when the signature is missing or fails. Nothing is deleted
  from the running install on failure.

### Changed

- Dependencies: `pdfium-render` 0.9.5 → 0.9.6, `anyhow` 1.0.104 → 1.0.105
  (Dependabot, CI-verified).

## [0.6.0] - 2026-11-29

### Changed

- **Release integrity: one source of truth for published artefacts**
  (`.github/workflows/release.yml`): the "Collect artifacts" step globbed every
  archive under `dist/`, so `SHA256SUMS.txt` carried two conflicting lines for
  `rubric-windows-x86_64.zip` (the package zip and the release-build zip share a
  basename) and `sha256sum -c` failed against the file users actually download.
  The published set is now declared once and the upload reads that same list,
  so the manifest and the release cannot drift; a declared-but-missing artefact
  or a duplicate basename fails the job instead of shipping silently. The
  previously unused `ARTEFACTS` plumbing is gone.
- **Every published archive is verified to bundle the PDFium runtime**
  (`.github/workflows/release.yml`): a new gate inspects each archive this Linux
  runner can read natively and fails the release when the runtime is absent
  (linux-arm64 is exempt — it uses the pure-Rust `hayro` engine).

## [0.5.1] - 2026-05-15

### Changed

- Bump version to 0.5.1
