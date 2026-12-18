# Changelog

All notable changes to this project will be documented here. Format: semantic-ish for this repo (Added/Changed/Fixed/Docs).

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

## [Unreleased]

### v0.8.6

v0.8.6 work in progress (spec: docs/specs/v0.8.6-release.spec.md). Adds PNG/SVG image stamps with file picker, corner resize handles with aspect-lock (Shift to unlock), and full accessibility coverage.

#### Added

- **P1 — image stamp loading and rendering (pending)**: the Stamp tool gains an **Image stamp** section in its inspector with a **Load image...** button (AccessKit-labelled) that opens a native file picker filtered to `.png` and `.svg`. Selected images are validated (size, format, dimensions), stored as data URLs in the project, and rendered on the canvas at a default 72×72 pt size.
- **P2 — image stamp resize handles (pending)**: selected image stamps display four corner resize handles and a center move handle. Dragging a corner handle preserves the image's aspect ratio by default; holding Shift while dragging unlocks the aspect ratio. Aspect-lock uses the same math as the existing Line/Arrow octant constraint.
- **P3 — a11y + tests pass (pending)**: both "Load image..." buttons are AccessKit-labelled (`"Load image"`); four kittests cover load-and-place, aspect-locked resize, Shift-unlocked resize, serialisation round-trip, and a regression test that custom text stamps and `%DATE%` stamps still work. All user-visible strings use ASCII `->` (no Unicode arrows).

### v0.8.3

v0.8.3 work in progress (spec: docs/specs/v0.8.3-release.spec.md). Wires the
Compare Project diff CSV export into the dialog, hardens the Markups List
export, and adds custom text stamps.

#### Added

- **P1 — compare dialog CSV export button (PR #342)**: the Compare Project
  dialog gains an **Export diff CSV...** button, enabled whenever a diff
  loaded and is non-empty. It writes via the existing
  `data/export.rs::write_diff_csv` (atomic temp-file write, RFC 4180,
  columns: `change,page,kind,author,subject,status_before,status_after,id`)
  through an rfd save dialog defaulting to `rubric-diff.csv`; the status
  message names the file only, never the full path (NFR2). Covered by a
  kittest click-through that asserts the written bytes equal `write_diff_csv`
  output for the same diff and that the button is hidden for an empty diff
  or a load error.
- **P3 — custom text stamps (pending)**: stamps gain a user-text variant
  (`StampPreset::Custom`, up to 32 characters) alongside the five built-in
  presets, drawn in the preset's amber; serialization stays
  backwards-compatible with 0.8.2 project files.

#### Changed

- **P2 — Markups List export hardening (pending)**: the panel's filtered-view
  CSV export moves to the shared atomic `data/export.rs` writer pattern; the
  status message will stop showing the full path (NFR2 fix). Columns are
  unchanged: `Page,Kind,Author,Subject,Status,Measurement,Comments`.

#### Fixed

- **P4 — a11y**: a11y is folded into each implementation slice; every new
  widget ships AccessKit-labelled (P1's kittest covers the button through the
  AccessKit tree; P2/P3 workers label their own widgets).

## [0.8.1] - 2026-12-14

Maintenance release (spec: docs/specs/v0.8.1-release.spec.md). Dependency and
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
