# Roadmap

Rubric's plan toward a **finished** application (guide §6, §9). Readiness is
computed **only from verified evidence** — a CI-green `cargo test`/`clippy`
run or hands-on verification on the primary local platform (Linux, aarch64).
Never from intention.

**Evidence source of truth:** `REQUIREMENTS_TRACEABILITY.md` (requirement →
feature → module mapping) and `docs/spec/README.md` (the 57 feature IDs).
This file is the staged, milestone view over those.

---

## Readiness (2026-11-14)

| Measure | Value | Evidence |
|---|---|---|
| Requirement groups fully done | **18 / 18 (100 %)** | `REQUIREMENTS_TRACEABILITY.md` — all R-S rows marked DONE (R-S-018 Bates closed 2026-11-06) |
| Requirement groups partial | 0 / 18 | — |
| Requirement groups not started | 0 / 18 | — |
| Feature IDs done (57 total) | **57 / 57 (100 %)** | `docs/spec/README.md` — 52 original IDs + F-801–F-805 (Bates), all shipped; reconciled 2026-11-06 |
| Feature IDs open | 0 | — |
| CI | green on `main` | fmt · clippy `-D warnings` · tests · release build |
| Primary-platform install | verified | installed from CI artefact and launched (Linux aarch64, Crostini) |

Change to any percentage requires a linked CI run or a recorded hands-on check
in `PROGRESS.md`.

---

## Milestones

### v0.8.15 - Panels/tables (design-audit sprint 2)

Second design-audit train, from the post-v0.8.13 audit queue. Two panel
usability defects re-verified on main @ 638117a (post-v0.8.14 hotfix):
the Inspector has no scroll container (content clips when it exceeds the
panel height), and the Quantities panel hand-draws its rows with no column
alignment, header, or virtualisation. Owner-recommended order: the two
user-facing panel fixes first (P1/P2), then a11y/tests, docs, release.

- [ ] **P1**: Inspector scroll - wrap the inspector body in
      `egui::ScrollArea::vertical` with a stable `id_salt` so scroll state
      survives; keep sticky header / section labels if cheap. kittest: tall
      content produces a scrollbar, scrolling to the bottom reaches the
      last section.
- [ ] **P2**: Quantities table rebuild - `egui_extras::TableBuilder` with
      aligned columns (condition / qty / unit), header row, selectable rows
      retained. Snapshot baselines updated in the same PR.
- [ ] **P3**: a11y + tests for P1/P2 - contrast for any new colour roles via
      the existing a11y-contrast gate; AccessKit comes free from labels; no
      fabricated kittests (assert observable behaviour, per the v0.8.13 P4
      finding).
- [ ] **P4**: docs slice - CHANGELOG 0.8.15, ROADMAP entry, USER_GUIDE panel
      sections.
- [ ] **P5**: release - version bump, dated CHANGELOG, measured tokens, tag
      `v0.8.15`, release notes, post-release sweep.

Not in scope (deferred, do not silently pull in):

- Sprint 3 design-system enforcement (colour-literal sweep, font loading) -
  separate future train.
- Save Profile trust defect - already fixed (#419/#413 era); verify only.

---

### v0.8.13 - Shell subtraction + find-bar centring (design-audit sprint 1)

First train after the ranked-gap list closed (gaps #1-#15 all shipped
through v0.8.12). This train is design-driven, from the 31/12/2026
audit (48/100 paid-tool feel). Owner-recommended order: defects first,
then shell subtraction. Inline spec: this entry carries its own
requirements (docs/specs/ retired, PR #409).

- [x] **P1**: find-bar centring + Edit-menu entry - SHA: 4ad7d6d + close the two honest
      gaps left open by v0.8.12 P2 (noted in that entry): stepping to a
      hit centres the canvas on the hit rect (not just the page), and
      `Ctrl+F` gets an Edit-menu entry alongside the keyboard shortcut.
      kittest: step-to-hit centres rect; menu entry opens the bar.
- [x] **P2**: shell subtraction - merge Quick Access into the Main - SHA: ec0df4a
      Toolbar (they duplicate each other), give CommandButton real
      hover/active/disabled states, add toolbar overflow (no clipping at
      narrow widths), and make the status bar reflect real state.
      Snapshot baselines updated in the same PR.
- [x] **P3**: designed empty state - replace the stale - SHA: 44461a1
      `shell_empty_state` baseline (identical SHA since v0.7.0,
      unthemed, v0.7.0 status bar) with a designed empty state; welcome
      panel from v0.8.11 P2 is the starting point.
- [x] **P4**: a11y + tests - contrast proof for any new colour roles
      (a11y-contrast CI gate), AccessKit names on new/changed controls,
      kittest coverage for the shell changes. SHA: 94f666e.
      **Shipped 2027-01-02, PR #440:** egui 0.38 registers accessible
      labels automatically from visible widget labels, so the slice
      asserts observable behaviour instead; two fabricated kittests
      (wrong labels, find-bar queried while closed) were removed as
      redundant with the passing P1 test.
- [x] **P5**: docs slice - CHANGELOG 0.8.13, ROADMAP entry, USER_GUIDE
      shell-section updates, README feature list if claims change.
      **Shipped 2027-01-02, PR #442 + #444:** CHANGELOG 0.8.13
      section (P1-P4 bullets), ROADMAP ticks, USER_GUIDE find-bar /
      toolbar / status-bar / empty-state updates.
- [x] **P6**: release - version bump, dated CHANGELOG, measured tokens,
      tag `v0.8.13`, release notes with a captured screenshot of the
      slimmed shell, post-release sweep. **Shipped 2027-01-02, PR #TBD
      (this slice).**

Not in scope (deferred, do not silently pull in):

- Sprint 2 panels/tables (Inspector scroll, Quantities table) - v0.8.14+
- Sprint 3 design-system enforcement (colour-literal sweep, font loading)
- Save Profile trust defect and takeoff confirm - already fixed in the
  audit-driven PRs (#419/#413 era); verify, do not re-open.

---

### v0.8.12 - Text search / find bar (gap #9, final slice)

Search train (inline spec: this entry is the requirements doc; the old
`docs/specs/` tree was retired in the post-v0.8.11 cleanup, PR #409, so
this entry carries its own requirements). Closes the last open item of
ranked gap #9: PDFium per-character text extraction and rotated-page
anchoring shipped 2026-12-06, and glyph-range anchoring is proven; what
remains is finding text. A reviewer searching a 400-page set today has
no way to locate a term without reading pages.

- [x] **P1**: search index - `data/search.rs`: build a per-document,
      per-page match index from the existing extracted text cache
      (line cache, real per-char boxes), case-insensitive substring
      query returning `(page, line, char-range)` hits in page order;
      pure domain, unit-tested without a window
- [x] **P2**: find bar UI - `Ctrl+F` (and Edit menu) opens a find bar in
      the top bar; query field, match counter ("3 of 42", honest
      "No matches"), Next/Prev buttons + Enter/Shift+Enter, Escape
      closes and restores focus; jumping reuses `jump_to_page` and
      centres the canvas on the hit rect. **Shipped 2026-12-31,
      PR #424, partial:** the overlay, counter, stepping, Escape, `F3` /
      `Shift+F3`, AccessKit names and `jump_to_page` all landed. Two
      sub-claims did **not**: there is no Edit-menu entry (only `Ctrl+F` /
      `Cmd+F`, wired at `app.rs` `toggle_find_bar`), and stepping jumps to
      the hit's *page* but does not centre the canvas on the rect. Both
      are still open; the centring half is the honest gap for v0.8.13 shell
      work.
- [x] **P3**: hit highlight - paint matched rects on the visible page
      via the existing highlight paint path with theme colours only
      (no hard-coded RGB; a11y-contrast CI gate), cleared when the bar
      closes. **Shipped 2026-12-31, PR #426:** rects come from unioning
      the same per-char boxes the search matched on
      (`hit_page_rect`, `app.rs`), painted with
      `ui.visuals().selection.bg_fill` so high-contrast is honoured
      automatically; the current match is a stronger wash; painting is
      skipped for export; `FindState::reset` clears `hit_rects`. Note the
      spec's "cleared when the bar closes" is met by the paint gate
      (`visible && !is_export`), not by clearing state: closing the bar
      hides it, `reset()` is what clears. Pure test
      `hit_page_rect_unions_char_boxes` covers the union, the out-of-range
      span and the zero-area span.
- [x] **P4**: a11y + tests - AccessKit labels on find bar controls
      (name "Find", "Next match", "Previous match"), kittest coverage
      for open/close/navigate flow, contrast proof for the highlight
      colour in both themes
- [x] **P5**: docs slice - CHANGELOG 0.8.12, USER_GUIDE "Finding text"
      paragraph, this roadmap entry
- [x] **P6**: release - version bump, dated CHANGELOG, measured tokens,
      tag `v0.8.12`, release notes with a captured screenshot of the
      find bar with a hit highlighted, post-release sweep

Not in scope (explicitly deferred, do not silently pull in):

- Regex or whole-word toggles, match-case toggle (add in v0.9+ if wanted)
- Search across markup comment text (PDF text only for now)
- Symbol auto-count (still "proposals only, never silent commits")
- MCP takeoff bridge (blocked pending owner decision)

---

### v0.8.11 - First-run palette + navigation chrome (gap #15)

Chrome train (spec `docs/specs/v0.8.11-release.spec.md`): typed
page-number entry in the top bar, toolbar group open/closed state
remembered across launches, and an empty-state welcome panel so a new
user's first five minutes are guided.

- [x] **P1**: page-number entry - editable page field in the top bar
      page nav, Enter commits a clamped jump through the existing
      `jump_to_page` path, Escape restores and defocuses (spec R1) +
      R5 first two tests, topbar only
- [x] **P2**: group persistence + welcome panel - toolbar group
      open/closed state saved to prefs and restored at startup (spec
      R2), empty-state welcome panel with open/sidecar/tool pointers
      and one Open action (spec R3, R4) + remaining R5 tests
      (toolbar_runtime/prefs + canvas empty-state)
- [x] **P3**: a11y hardening - R4 contrast proof and AccessKit audit of
      the new widgets (a11y-contrast CI is the gate)
- [x] **P4**: docs slice - CHANGELOG 0.8.11, USER_GUIDE "Navigating
      pages" + "First launch" paragraphs, this roadmap entry, capability
      inventory + gap-analysis item 15 closure note (spec section 5 P4)
- [x] **P5**: release - version bump, dated CHANGELOG, measured tokens,
      tag `v0.8.11`, release notes with a captured screenshot of the
      welcome panel and the page field, post-release sweep (spec
      section 5 P5)

### v0.8.10 - On-page live legend markup (gap #11)

Markup train (spec `docs/specs/v0.8.10-release.spec.md`): new `Legend`
markup kind placed by drag, rendering live whole-document status counts
at paint time, palette placement, a11y hardening, docs.

- [x] **P1**: domain + paint - `MarkupKind::Legend` (`domain/markup.rs`,
      spec R1), `legend_rows` paint-time whole-document counts helper
      (spec R2), canvas paint path (spec R3), live-count unit/kittest
      tests (spec R7)
- [x] **P2**: UI wiring - palette entry + drag-to-place via the existing
      rubber-band flow (spec R4), Markups List/Inspector labels and
      generic select/move/resize/delete/undo (spec R5), sidecar
      persistence round-trip (spec R6)
- [x] **P3**: a11y hardening - AccessKit labels on the new palette entry
      and the placed markup, combined legend text label
      ("Legend: Open 3, ..."), swatch contrast check against the page
      background (a11y-contrast CI is the gate)
- [x] **P4**: docs slice - CHANGELOG 0.8.10, USER_GUIDE "Placing a
      legend" paragraph, this roadmap entry, capability inventory +
      gap-analysis item 11 closure note (spec section 5 P4)
- [x] **P5**: release - version bump, dated CHANGELOG, measured tokens,
      tag `v0.8.10`, release notes with an embedded screenshot of a
      placed legend, post-release sweep (spec section 5 P5)

### v0.8.9 - PDF summary report (gap #10)

Report export train (spec `docs/specs/v0.8.9-release.spec.md`): PDF
format for the grouped summary report, title page with status counts,
per-section entry tables with page footers, UI wiring, a11y hardening,
docs.

- [x] **P1**: data-layer PDF writer - `write_report_pdf` in
      `data/report_pdf.rs` (lopdf standard-14 fonts, title page, section
      tables, "Page N of M" footers, non-Latin-1 placeholder, atomic
      temp-file write), lopdf-parsed unit tests - on main (PR #384,
      squashed db72ee7)
- [x] **P2**: UI wiring - Export Report dialog format choice (Text /
      JSON / PDF), write-through menu action, status messages, kittest
      coverage - on main (PR #386, squashed 80d823d)
- [x] **Screenshot tooling**: `#[ignore]`d kittest capture test +
      `scripts/release-screenshots.sh` so release notes can embed feature
      screenshots - on main (PR #387, squashed 6a49cff)
- [x] **P3**: a11y + test hardening - AccessKit labels on new dialog
      controls, a11y checklist sweep - folded into P2 (labels ship in the
      dialog wiring; AccessKit tree evidence and the a11y checks stay
      green in CI on every v0.8.9 PR)
- [x] **P4**: docs slice - CHANGELOG 0.8.9, USER_GUIDE PDF export
      paragraph, this roadmap entry, capability inventory gap #10 row -
      on main (PR #388, squashed 5812e2c)
- [x] **P5**: release - version bump, CHANGELOG date stamp, tag
      `v0.8.9`, measured tokens, release notes, post-release sweep -
      this commit covers the version bump and token record; tag follows
      merge

### v0.8.8 — Multi-select + batch editing (gap #2)

Selection and batch train (spec `docs/specs/v0.8.8-release.spec.md`):
canvas multi-select gestures, one-undo batch move/delete/status, shortcuts,
Markups List selection highlighting, docs.

- [x] **P1**: multi-select canvas gestures — Shift+click add/remove with
      primary, Ctrl+click toggle, rubber-band selection on empty canvas,
      press-origin drag classification, selection rings for every member —
      on main (PR #371, squashed 2f271f7, CI runs 50577292400/50577292396/50577292331)
- [x] **P2**: batch operations + Markups List multi-select — one-undo batch
      move (pre-drag stash rebuilt as [pre, moved] history), batch delete
      with "Deleted N markups" message, batch status via
      `pending_status_apply` intent from Inspector/list with locked-row
      filtering, Ctrl+A with list hover + Esc clear, selected-row
      highlighting — on main (PR #372, squashed 4605b18, CI runs
      50595622978/50595622979/50595623018)
- [x] **P3**: a11y + tests polish (AC-1..AC-3) — real Delete-key events,
      strengthened multi-selection control markup, Esc-latch regression
      folded into R7 — on main (PR #374, squashed 5b0ffec, CI runs
      50598011359/50598011360/50598011380)
- [x] **P4**: docs slice — CHANGELOG 0.8.8, USER_GUIDE multi-select and
      batch status paragraphs, this roadmap entry — on main (PR #373,
      squashed ee1286f)
- [x] **P5**: release — this commit covers the version bump and token
      record; tag follows merge (62,446,243 tokens this release via
      scripts/measure-token-usage.py, cumulative 1,336,629,837)

### v0.8.7 — Export flatten hardening (gap #1 completion)

Production hardening train (spec `docs/specs/v0.8.7-release.spec.md`):
worker-thread execution, progress dialog, cancellation, shortcuts, UI tests
and docs for PDF flatten/export.

- [x] **P1**: export worker infrastructure — `export_worker` /
      `spawn_export_worker` (thread + bounded(1) progress channel +
      cooperative cancel at tick boundaries), page-subset pruning,
      `ExportProgress` / `DataError::Cancelled` — on main (restore chain
      e570282..1fcff14, CI run 50542651552)
- [x] **P2**: progress dialog + cancel + shortcuts (Ctrl+Shift+E /
      Ctrl+Alt+E) with kittest coverage — on main (PR #369, squashed
      6c36899, CI run 50553957945)
- [x] **P3**: docs slice — CHANGELOG 0.8.7, USER_GUIDE export progress +
      shortcuts, this roadmap entry — on main (PR #370, 3df34e5)
- [x] **P4**: release step — version bump, tag `v0.8.7` at 6693eab,
      measured tokens 21,895,336 (cumulative 1,250,473,905), release
      published with 11 assets (installers for Linux/macOS/Windows plus
      checksums and minisign signature) at
      https://github.com/Perchemop/rubric-desktop/releases/tag/v0.8.7.
      Required fixing two long-broken packaging steps first: AppDir
      top-level icon for the new appimagetool (13ef055) and a SIGPIPE
      rejection of good tarballs in the PDFium guard (6693eab) — the
      first release since v0.8.5 to actually ship installer assets.

### v0.1.0 — first functional test build (guide §6.1 hard gate)

**Status: criteria met — tag pending.**

| §6.1 requirement | Status | Evidence |
|---|---|---|
| Installable / runnable on primary local OS | ✅ | installed from CI artefact, launches (`PROGRESS.md` 2026-10-24) |
| One real end-to-end workflow with real data model + persistence | ✅ | draw → measure → review → save `.rubric.json` → reopen |
| App identity (original name, window title, theme) | ✅ | "Rubric", themed, light/dark (F-602) |
| Crash stub | ✅ | panic hook + captured report + review/cancel dialog (crash-report crate) |
| Update-check stub | ✅ | version query + GitHub Releases check, fail-soft offline (update-check crate) |
| CI green (fmt, lint, tests, primary OS build) | ✅ | every push to `main` |
| Docs (README build/run, CHANGELOG 0.1.0 entry) | ✅ | README, CHANGELOG |
| Legal baseline (LICENSE, ATTRIBUTION, no secrets/assets) | ✅ | MIT; `ATTRIBUTION.md`; legal checklist §2.5 |
| Tag `v0.1.0` published as GitHub Release with honest notes | ✅ | [Release](https://github.com/Perchemop/rubric-desktop/releases/tag/v0.1.0) — 4 platform zips + SHA256SUMS, release run `40049997043` |

### v0.1.x — polish the shipped core

Small, low-risk completions; each its own Task + release.

- [x] F-401: zoom presets (50 / 100 / 200 %) in the View menu — v0.2-07
- [x] F-004: layer rename / reorder in the Inspector — v0.2-07 (layer-major paint order, default layer pinned)
- [x] F-103: floating note popover on the canvas pin — v0.2-08 (threaded comments via Markup::add_comment)
- [x] Installer polish: bundle PDFium in every artefact; record checksums — the
      packaging workflow fetches the pinned PDFium library on every platform and
      **fails** the job when absent (audit M27 amendment), and every GitHub
      Release publishes `SHA256SUMS` over the archives (`release.yml`)

### v0.2.0 — finish the review workflow

- [x] v0.2-01 domain foundation: Markups List (filter/sort/group), style presets, project diff (R-V02-01/02) — CI `40304244261`
- [x] v0.2-02 Markups List UI: resizable panel with search/status/author/subject/layer filters, all sorts and group modes, row selection + page jump, View toggle (R-V02-01) — PR #34
- [x] Compare Project UI (R-V02-02 diff half): File > Compare Project... dialog — pick a second `.rubric.json`, Added/Removed/Changed sections grouped by page, click-to-jump rows; shipped in v0.8.2 (spec `docs/specs/v0.8.2-release.spec.md`, PRs #334/#335; `write_diff_csv` CSV export library API in PR #336); dialog **Export diff CSV...** button wired in v0.8.3 (spec `docs/specs/v0.8.3-release.spec.md`, PR #342)
- [x] F-114: copy properties → apply style to other markups — v0.2-03 (visual style only, locked targets skipped, one snapshot)
- [x] F-115: z-order (bring forward / send backward / to front / to back) — v0.2-03 (page-scoped, boundary no-ops)
- [x] F-502: wire the existing `store::autosave` into the app loop (interval + status) — v0.2-04 (File > Auto-save, dirty-only, one write per interval)
- [x] F-507: `schema_version` field + forward-compatible load — v0.2-04 (load refuses unsupported versions)

### v0.3.0 — accessibility & robustness

- [x] F-605: accessibility pass — v0.2-09 (WCAG contrast maths + palette audit test, audited body-text colours, icon-button tooltips, `docs/a11y.md`)
- [x] Audit-fix wave v0.3-01: all 9 high-severity defects from `docs/audits/v0.2.0-full-audit.md` (version bump, unit conversion, count numbering, strikeout/underline/squiggly rendering, inspector commit/dirty, print errors, Fit Page, PDFium bundling tracked separately as H8) plus the in-scope medium findings — parallel subagent workstreams, one PR
- [x] **v0.3-02 Phase 1**: hayro-syntax page-size probing (H8) — PR #66 merged
- [x] **v0.3-02 Phase 2**: hayro rendering pipeline (H8) — PR #67 merged
- [x] **v0.3-02 Phase 3**: corpus fidelity tests (≥95% pixel match vs PDFium) — PR #74 merged
- [x] **v0.3-04 (M4)**: export/print report a failed PDF background instead of a blank page
- [x] **v0.3-04 (M5)**: fixed-DPI, page-cropped export/print — owner decision:
      crop to page bounds at 150 DPI; export render suppresses backdrop, page
      border, grid and rulers; PDF overlay cropped via `markup_intersects_page`
      — PR #88 merged (commit `8bc2601`)
- [x] **v0.3-05**: `lopdf` write support (Export PDF…) — PRs #79-84 merged
- [x] Process: `docs/capability-inventory.md` (guide II.27.3) — capability rows with source URLs, acceptance criteria and evidence (gap G3 in `docs/guide-compliance.md`) — 2026-10-30
- [x] Process: extract a `Host`/plain-`Ui` seam from `RubricApp` so `egui_kittest` can render real widgets to PNG as CI visual evidence (guide II.27.12, gap G4) — closed 2026-11-06 (PRs #134/#136/#138)
- [x] Empty / error states for every panel; no dead controls — shipped as audit item P0-5 (no document / no markups / empty filtered list / empty Tool Chest states; see `docs/capability-inventory.md`)
- [x] ~~`gitleaks` (or GitHub secret scanning) in CI~~ — done early 2026-10-24:
      push-protected secret scanning at repo level plus an in-CI pattern scan
      (`security.yml`, R-C-009) and CodeQL SAST (R-C-011)

### v0.4.0 — capability-gap follow-ups

Items from the ranked gap list in
`docs/research/v0.4-capability-gap-analysis.md`; they are not spec feature IDs,
so they do not move the 57-feature readiness table above.

- [x] **v0.4-01**: multi-select (gap #2) — Shift+click toggle + marquee drag — PR #86 merged
- [x] **v0.4-02**: batch status (gap #3) — `EditorAction::BatchStatus` +
      `Document::apply_status_to`, plus multi-select status dropdowns in the
      Inspector and the Markups List — PR #88 merged (commit `8bc2601`)
- [x] **v0.4-03**: duplicate markups (gap #6) — `Document::duplicate_markups` +
      `EditorAction::Duplicate` (Ctrl+D) — PR #93 merged (commit `8a70739`)
- [x] **v0.4-04**: flatten-to-PDF (gap #1) — per-page `export_page_to_pdf`
      (lopdf page pruning) + `export_all_pages_to_pdf`, File menu entries — PR #96 merged
- [x] **v0.4-05**: drag calibration (gap #4) — `Tool::Calibrate` two-click
      capture, `calibrate_scale()` in `domain/units.rs`, `CalibrationDialog` — PR #96 merged
- [x] **v0.4-06**: resize grips (gap #5) — `Corner` +
      `Markup::resize_bounds()` domain clamp, canvas corner-handle drag, plus
      segment-endpoint/path-vertex point handles and `Markup::move_point()` —
      PR #96 and PR #98 merged (follow-up commit `cac048b`)
- [x] **v0.4-07**: tool chest (gap #7) — `StylePreset::from_style()` +
      `save_named()`, "My Tools" panel (`ui/tool_chest.rs`), apply-at-creation — PR #96 merged
- [x] **v0.4-08**: editable Markups List console (gap #8) — inline status
      combo, filtered-view measurement totals, CSV export — PR #96 merged
- Gaps 1–8 of `docs/research/v0.4-capability-gap-analysis.md` are all closed
      (gap #5 fully: bounds resize, segment endpoints and path vertices — PR #98)
- [x] Audit follow-ups (PRs #90–#92): M18 zoom-sharp page raster, M24
      thread-locals into `UiState`, WCAG status text, M5 menu shortcut hints +
      Ctrl+A, Save-and-Quit

### F-606 — Profile/Workspace System (contract approved; infrastructure shipped)

Tracking entry for the spec at
`docs/spec/profile-workspace-system.spec.md`. F-606 contract is **approved** —
the underlying profile infrastructure was implemented and verified against the
approved research (`docs/research/bluebeam-*.md`, approved 2026-11-28) and
merged to `main` via PR #264 (commit 72d7932, CI green). The three readiness
counts above are unchanged: F-606 is not one of the 57 accepted F-IDs.

- [x] Schema reference recorded in `docs/profile-schema.md`; the
      schema-version, key-naming, and theme-key conflicts are resolved in the
      docs to match the implementation (`schema_version = 1`, camelCase
      tokens).
- [x] Domain model, `ProfileStore` (CRUD + import/export), migrations,
      predefined profiles, and the profile-manager UI ship in code.
- [x] Profile manager dialog wires Import (`ProfileStore.import_profile`) and
      Set Default (`active_profile`) end-to-end.
- [x] Auto-save on close (F-606 FR-23): the close-request handler in
  `app.rs::run_logic` saves the active profile when the preference is enabled
  and prompts on first close; the unsaved-project veto is preserved.
- [x] Verification: headless workflow tests + clippy `-D warnings` + fmt green
      through CI (PR #264).
- [x] Dead `save_active_profile_on_close` placeholder stub removed; the real
      close path lives in `app.rs`.
- [x] Resolve remaining spec/review conflicts and formally approve the F-606
      contract — **approved 2026-12-02** (no conflicts remain; infrastructure shipped).
- [x] Update `docs/user-guide/profiles.md` with reviewed evidence (screenshots pending; text updated to reflect shipped state).

### F-607 — Panel Docking & Splitting (shipped v0.6.1; PR #277)

Documentation added 2026-11-25 from the draft spec at
`docs/spec/panel-docking-splitting.spec.md`. F-607 is **implemented and merged** to `main` via PR #277 (commit 56cc495). All CI checks green.

- [x] Planned user guide recorded in `docs/user-guide/panel-docking.md`, with
      edge docking, split wheel, tab groups, floating panels, Panel Access Bar,
      `Ctrl+1`–`Ctrl+7`, predefined layouts, multi-monitor presentation context,
      tables/code blocks, and animated GIF placeholders.
- [x] `docs/panel-layout-schema.md` records the `PanelLayout` JSON Schema from
      `domain/panel.rs`, including `DockedPanel`, `SplitTree`, `FloatingPanel`,
      `PanelAccessBarState`, and `schema_version: 1`.
- [x] Source/spec differences are retained: `bookmarks` is an `Other` panel ID,
      `PanelId::default_shortcut()` and `PanelShortcutRegistry::default()`
      disagree, and presentation floating panels belong to `Profile` rather than
      `PanelLayout`.
- [x] Resolve spec/review conflicts and approve the F-607 contract — **approved 2026-12-02** (implementation complete, all tests pass).
- [x] Implement domain/UI operations, persistence, and keyboard handling; verify
      headlessly and through CI — **shipped in PR #277** (split wheel overlay, Panel Access Bar, unified toggle helpers, headless tests).
- [x] Replace animated GIF placeholders with reviewed evidence and mark F-607
      done — **evidence in CI run 46824868789** (all a11y, snapshot, check jobs green).

### F-608 — Toolbar Customization Dialog (complete; shipped v0.7.0)

Documentation added 2026-11-25 from the draft spec at
`docs/spec/toolbar-customization.spec.md`. F-608 spec **approved 2026-12-03**.
The 57 accepted F-ID readiness counts above are unchanged.

- [x] Planned user guide recorded in `docs/user-guide/toolbar-customization.md`,
      covering `Ctrl+Shift+T`, the four-pane dialog, add/remove/reorder,
      custom toolbars, Quick Access Area, fixed Properties Toolbar, global lock
      with per-custom override, profiles, shortcuts, tables/code blocks, and
      screenshot placeholders.
- [x] `docs/toolbar-command-reference.md` lists all 70 registered commands from
      `domain/commands.rs` with ID, name, icon key, shortcut, category, and
      description.
- [x] Source/spec differences are retained: eight registry categories versus the
      spec's "7 categories" wording, Markup Tools containing `stamp`, differing
      test/UI IDs, and duplicate or trailing-space shortcut strings.
- [x] Resolve spec/review conflicts and approve the F-608 contract — **approved 2026-12-03**.
- [x] Implement the toolbar domain model, registry-driven dialog, persistence,
      and keyboard handling; verify headlessly and through CI — registry-driven
      dialog (`all_commands()`), default toolbars populated in
      `ToolbarManager::new()`, full command execution mapping in
      `RubricApp::execute_toolbar_command`, profile layout roundtrip
      (quick access + properties + lock overrides), predefined profile
      toolbar configs for all 4 profiles, registry-id regression tests.
 - [x] Replace screenshot placeholders with reviewed evidence and mark F-608
      done only after spec approval, tests, and green CI.

### v1.0.0 — finished (guide §9)

- [x] All 57 feature IDs done; all 18 requirement groups DONE (CI-verified)
- [ ] Multi-platform installers verified hands-on (Linux ✅, macOS, Windows)
  - **Linux x86_64**: AppImage, .tar.gz, .zip — checksums verified against SHA256SUMS.txt (CI run 48297141988)
  - **Linux arm64**: .zip — checksum verified, binary launches (ELF valid, GUI init timeout expected headless)
  - **macOS arm64**: .dmg, .zip — pending (requires macOS machine)
  - **Windows x86_64**: .msi, .zip — pending (requires Windows machine)
- [x] §2.5 legal checklist clean for a public release — v0.4.0 re-run recorded
      in `PROGRESS.md` 2026-11-14 with CI run IDs (Security `43564978362`,
      CI `43564978340`, Package `43565006426`)
- [x] README/ROADMAP claims re-audited (no over-claiming) — 2026-11-14 docs
      slice (PDFium matrix, keyboard shortcuts, signed-release wording, Bates
      shipped, traceability counts reconciled)

### v0.5 — Design polish & systemisation (design & GUI audit, PR #101)

**Audit backlog P0 — High impact:**
- [x] Icon font/SVG set for tools, layers, Tool Chest, page nav (original egui-painter vector icons, `ui/icon_button.rs`)
- [x] Bundle UI font + tabular monospace for measurement readouts (adapted: egui-bundled Ubuntu-Light UI face + Hack tabular mono, licence-cleared; bespoke brand typeface optional)
- [x] Persist workspace layout — panel visibility, zoom, page in prefs (`AppPrefs`, P0-3)
- [x] Active-tool chip (always visible) (P0-4); keyboard shortcuts dialog shipped (PR #100)
- [x] Empty states for primary panels (no document, no markups, empty filtered list) (P0-5)

**Audit backlog P1 — Quality:**
- [x] Elevation + spacing + radius tokens (corner_radius + elevation 0–3, P1-6)
- [x] Segmented Inspector tabs (Selection / Properties / Comments / Measure / Settings) — tab bar + gated section content; Status legend, Layers and Scale stay visible by design
- [x] Virtualised Markups List (egui `ScrollArea` viewport culling; async thumbnails shipped 2026-11-14)
- [x] Single tool metadata source drives all UIs (`ToolMeta`/`TOOL_METADATA`, P1-9)
- [x] Persist Tool Chest library in prefs (P1-10)
- [x] Host/Ui seam + egui_kittest visual/a11y evidence G4 (guide II.27.12) — closed 2026-11-06: seam G4-1 (PR #134), AccessKit harness G4-2a (PR #136), kittest snapshot harness G4-2b (PR #138, ci.yml `snapshot` job + committed baseline PNG).

**Audit backlog P2 — Later:**
- [x] Text-anchored highlight/strikeout (part 1 foundation: `MarkupGeometry::TextAnchor`; part 2: PDF text extraction via pdfium-render's public page-text API, snapped Highlight creation and text-anchored strikeout/underline/squiggly rendering — PR #131 merged; rotated-page anchors a documented limitation)
- [x] Focus / reading mode (P2-13)
- [x] Dual-unit rulers (P2-14)
- [x] UI scale + high-contrast preference (UI scale PR #116; high-contrast mode via View ▸ High Contrast)

**Guide §12.1 suite standards (audit approved 2026-11-04):**
- [x] Token ledger `docs/tokens.json` + release-workflow update + release-notes reference (guide §12.1)
- [x] In-app subtle version + release-notes popup with history/usage/token metrics (guide §9, §12.1)
- [x] Signed releases + checksum-verified `SHA256SUMS.txt` + in-app signature verification (guide §12.1, PR #175) — the app verifies the manifest signature when a newer release is offered; portable self-replace install shipped for Linux (2026-12-06 slice: verified-zip extraction, atomic swap with rollback, "Restart now" prompt, persisted failure note; other platforms keep the installer flow).

**Audit follow-ups:**
- [x] Automated **AccessKit + snapshot** evidence (A1/G4 — **closed 2026-11-06**):
      egui_kittest drives the real shell headlessly (widgets queryable/clickable
      through the AccessKit tree, icon buttons named via `labelled_by`, PR #136)
      and a required macOS `snapshot` CI job renders the shell and compares it
      to the committed baseline PNG, with an artifact-based re-baselining
      round-trip (PR #138)
- [x] Focus ring audit (see `docs/a11y.md`)
- [x] High-contrast preference (P2-15)
- [x] Text labels when narrow panels use icons only (audited; panels keep min widths)

### v0.6 — Bates numbering (shipped in v0.3.0)

Shipped in v0.3.0 (PRs of 2026-11-05): sequential page stamping for legal
/ document-review workflows, as a **non-destructive overlay** (source PDF never
modified). Spec F-801–F-805; capability inventory row 32.

- [x] Configurable prefix / suffix / start number / digit padding (with first/last stamp preview)
- [x] Placement (corner, margin) and stamp font size
- [x] Page range (all / from-to) with an honest "N of M pages" count
- [x] Ghosted canvas overlay preview (follows pan/zoom; shows when enabled)
- [x] Stamped export + print (flattened PDF, page image and print all carry the stamp)

### v0.5.0 — Takeoff quantities (shipped 2026-11-23)

Capability mapping for quantity-takeoff features (quantity list, derivations,
takeoff-shaped export) inspired at capability level by public takeoff tools.
**Owner approval recorded 2026-11-18** in `DECISIONS.md`; implementation shipped
as **PR #230** (merged `8273d2a`; CI 44898960667, Security 44898960738 — both
SUCCESS), with the UI-redesign integration and the bottom-tab snapshot fix in
**PR #234** (merged `1e73b3e`).

- [x] Quantity list panel aggregating all measure markups by kind with per-item names (PR #230 — T6 bottom-panel Quantities tab)
- [x] Wall-surface derivation (perimeter measure × entered height, recomputed on geometry/scale/unit change) (PR #230)
- [x] Takeoff-shaped CSV export (aggregated items with name, kind, quantity, unit, page; totals per kind) (PR #230 — T5)
- [x] Markup→condition assignment UI (inspector combo + context-menu batch assign/unassign) (PR #230 — T7)
- [x] Condition create/edit dialog with validation, Esc/⏎ handling, delete confirmation (PR #230 — T8)
- [x] Quantities-tab visibility persisted in `AppPrefs` (`show_quantities`, `quantities_tab_selected`) (PR #230 — T9)
- [x] **Publish the v0.5.0 release** — `CHANGELOG.md` carries `[0.5.0] - 2026-11-23`, the v0.5.0 tag exists on GitHub, and `apps/rubric/Cargo.toml` shows version `0.5.0`.
- [x] **Publish the v0.5.1 release** — `CHANGELOG.md` carries `[0.5.1] - 2026-11-28`, the v0.5.1 tag exists on GitHub, `apps/rubric/Cargo.toml` shows version `0.5.1`, and all 11 platform assets + `SHA256SUMS.txt.minisig` are attached to the GitHub Release (all checks green).
- [ ] Symbol auto-count from a chosen example (optional/stretch; proposals only, never silent commits) — **Out of scope for v0.5**, may revisit in v0.6+
- [ ] Optional MCP-client bridge to a user-installed takeoff server (**owner decision required** — never bundled, off by default; see `docs/research/takeoff-quantities.md` §3) — **Blocked pending owner decision**

**Core takeoff capabilities shipped (T1-T5):**
- **T1**: Domain types (`takeoff.rs`): `TakeoffCondition`, `ConditionKind`, `TakeoffSettings`, `TakeoffError`; `QuantityRow` struct; `Project.takeoff` field; `Markup.condition_id` field with legacy-load + roundtrip tests
- **T2**: Markup assignment (`assign_condition()` with kind-matching validation, WallSurface accepts Perimeter+Length)
- **T3**: Quantity computation (`quantity_rows()` computes Linear, Area, Perimeter, WallSurface, Count with hidden layer exclusion, mixed units detection)
- **T4**: Condition CRUD (`create_condition()`, `rename_condition()`, `delete_condition()` with 128 cap)
- **T5**: CSV export (RFC 4180 compliant, atomic write, worker off-thread)

### Community, security and operating hygiene — done 2026-10-24 (guide Part II)

Not product features: tracked as R-C-001…R-C-012 in
`REQUIREMENTS_TRACEABILITY.md`, so the 57-feature readiness above is
unchanged by this work.

- Community files: `CODE_OF_CONDUCT.md`, `SECURITY.md` (threat model +
  incident response), `ACCESSIBILITY.md`, `VISION.md`, `GOVERNANCE.md`,
  `CONTRIBUTORS.md`; issue templates (bug / feature / **accessibility**)
  and the PR template gained the accessibility checklist.
- CI security: `security.yml` — secret-pattern scan, PR dependency review,
  `cargo-deny` licence/advisory gate (`deny.toml`), SBOM (SPDX + CycloneDX),
  CodeQL SAST; `.github/dependabot.yml` (cargo + actions, weekly).
- Repository posture: branch protection on `main` (required check `check`,
  admin-enforced, no force pushes), private vulnerability reporting,
  Dependabot security updates — all enabled and API-verified 2026-10-24.
- Governance/API hygiene: a11y/area labels created; Discussions enabled;
  name-conflict check (Q28), employer/IP note (Q29), licence question
  (Q-LIC-1) and the six Part II §26 decisions recorded in
  `docs/assumptions-and-questions.md`; metrics statement in `docs/metrics.md`.

### Post-v0.3.0 audit queue (2026-11-07)

Open items from the documentation/readiness audit, in its priority order.
Ticked items carry their merge evidence; the rest need their own slice and
evidence.

- [ ] Hands-on macOS + Windows installer smoke (install → import → mark → export → print) — v1.0 gate, needs machines
- [x] Issue #29 dependency refresh (egui/eframe 0.37, ureq 3.x, rfd 0.17) — PR #160 (code + lock; 3-OS `Package` validation and run IDs recorded in `PROGRESS.md`)
- [x] Split god files: `ui/app.rs` (~130 KB), `ui/canvas.rs` (~106 KB), `domain/markup.rs` (~77 KB) — PR #160 (app.rs → app_{canvas,inspector,markups_list,pages,status,tool_chest}.rs; markup.rs → markup_{comment,geometry,measurement,stamp}.rs; canvas.rs helpers → canvas_geom.rs; no behaviour change intended)
- [x] Async page thumbnails — PR #160 (Slices 1–3: worker thread + pages sidebar), PR #169 (Slice 4: disk cache eviction), PR #167/#175 (Slice 5: canvas page background on the shared worker). All five slices shipped; no UI-thread raster or decode remains on the live canvas path
- [x] Glyph-range (not whole-line) text anchoring for highlight/strikeout; rotated-page text-anchor fidelity — shipped 2026-12-06: extraction carries pdfium's real per-character boxes (the canvas's synthetic equal-width split is gone) and maps every box through the page's `/Rotate` quarter-turn into display space, so anchors land where rotated pages draw the text; whole-line fallback on miss-clicks unchanged (tests: quarter-turn mapping, real per-char widths, /Rotate 90 display-space anchoring + snapping)
- [x] Signed releases + checksum-verified `SHA256SUMS.txt` + in-app signature verification (guide §12.1, PR #175); portable self-replace install implemented for Linux (2026-12-06 slice: zip extraction, atomic swap with rollback, stale-backup cleanup at next start, self-update failures persisted through prefs). Implemented only; evidence comes from CI on merge. macOS/Windows/AppImage/deb/msi flows stay out of scope.
- [x] Optional: minimap — shipped in the P2 batch (PR #157, merge commit `76309b0`, 2026-11-08; overlay originally P2-16/PR #119)

### UI/UX audit queue (2026-11-07, `docs/audit-ui-2026-11-07.md`)

P0 items from the UI/UX audit were fixed and merged in PR #148 (replace-dialog
dead end, drag-drop + first-run CTA, theme-aware toolbar, AccessKit naming,
Ctrl+Shift+S, honest menus). The remaining queue, in priority order:

- [ ] P1-1 Severity-coloured status + toasts; dedicated messages (no "Snapshot: …", no raw UUIDs) — **largely complete (PR polish/ui-audit-fixes)**: severity colours + human messages; toast layer live with one `TOAST_DURATION_SECS` constant and text severity prefixes; the direct `ui.status` bypass closed — all panel status writes go through `UiState::set_status` (canvas, inspector, markups list, quantities, tool chest, pages, menus), and severity colours are theme-aware, WCAG 4.5:1-proven in both themes. Remaining: audit any newly added status call sites in future slices.
- [x] P1-2 Move heavy work off the UI thread (print/export render, report submit, Highlight text lookups, page backgrounds, thumbnails) — **complete 2026-12-02**: page backgrounds + thumbnails on the shared render worker (PRs #160/#169/#167/#175), Highlight text lookups hit a per-(file, page) line cache, export/print render on a dedicated `ExportPrintWorker` (PR #279, commit 2293f4c), and the bug-report HTTP submit on a worker thread with a "Sending…" state and outcome drain (PR #283, commit f97346e) — all CI-verified
- [x] P1-3 Inspector tabs become the sole navigator (no decorative tab strip) — closed by the UI redesign T2 (2026-11-21): the five tabs are gone; sections are derived from the selection
- [x] P1-4 Bates/settings edits commit undo snapshots on drag-stopped/lost-focus only
- [x] P1-5 Scroll pans; Ctrl/⌘+scroll zooms (or a setting)
- [x] P1-6 Tool Chest rows fit the default panel width; disabled-with-hint "Apply to Selection" — rows now wrap within the 210 px panel and "Apply to Selection" is always rendered, disabled with a "Select a markup first" hint when the selection is empty
- [x] P1-7 Stroke colour edit preserves fill hue/alpha
- [x] P1-8 Cursor affordances (crosshair/move/resize/I-beam) + theme-aware marquee — code landed; the muted "Rendering page…" label still has no recorded contrast check in `docs/a11y.md`
- [x] P1-9 Canvas + thumbnails accessibility (AccessKit nodes, keyboard nudge) — **done**: canvas has AccessKit Role::Image label, page thumbnails have AccessKit Role::Button labels, arrow keys nudge selected markup(s) by 1 pt
- [x] P1-10 Unify the two tool pickers (one grouping, one source of truth) — **done**: both top bar dropdown and left panel Toolbox use TOOL_FAMILIES as single source of truth, Tool::Calibrate added to both pickers
- [x] P1-11 Workspace prefs survive project installs; restore show_pages/focus_mode/show_minimap; expose ui_scale — **done**: prefs restored in new_headless(), View menu has UI Scale slider (50-200%)
- [x] P1-12 Rewrite the Keyboard Shortcuts dialog + USER_GUIDE.md against the real input map — **done**: removed false claims (Ctrl+N, Esc-fullscreen), added missing shortcuts (Ctrl+I, Ctrl+P, Ctrl++/Ctrl+-, Ctrl+0, PageUp/PageDown, Tab)
- [x] P2 batch (see audit doc §P2) — fully shipped 2026-12-06 across PRs #167, #148, #157, #294, #296, #297, #298, #299 and the closing icon-vocabulary change: page-nav order, comment dates, minimap navigation, Delete confirmation, dead `MarkupKind::glyph()` table removal, type-scale tokens in canvas/sidebar chrome, resizable Inspector, guide table rendering, and the last glyph button (row menu "⋯" became the text "More"; U+22EF is gone from the UI). The post-v0.3.0 queue retains the items that need machines or later slices: hands-on macOS/Windows installer smoke, glyph-range text anchoring, signed-release self-replace install.

### v0.8.3 — compare CSV export wiring, list-export hardening, custom text stamps

One-feature release train (spec `docs/specs/v0.8.3-release.spec.md`); items
from the ranked gap list are annotated there, not in the 57-feature table.

- [x] **P1**: Compare dialog **Export diff CSV...** button — writes the
      current diff via `data/export.rs::write_diff_csv` (atomic, RFC 4180),
      file-name-only status, hidden for empty diffs/load errors; kittest
      byte-equality + gating tests — PR #342 merged
- [x] **P2**: Markups List filtered-CSV export hardening — shared atomic
      writer, no full path in the status message (gap #8 partial, part 2)
      — PR #343 merged
- [x] **P3**: custom text stamp — `StampPreset::Custom(String)` (up to 32
      chars), backwards-compatible serialization, picker text field, amber
      rendering (gap #12 partial, part 1 of 3; %DATE% tokens and image
      stamps remain) — PR #346 merged
- [x] **P4**: a11y pass over the new widgets (AccessKit labels on button,
      picker, etc.)
- [x] **P5**: docs slice — PR #344 merged; **P6**: release step (version bump,
      tag `v0.8.3`, measured tokens) — PR #345 merged

---

### v0.8.4 — unscaled-page measure prompt, live measure badge, %DATE% stamps

One-feature release train (spec `docs/specs/v0.8.4-release.spec.md`); items
from the ranked gap list are annotated there, not in the 57-feature table.

- [x] **P1**: unscaled-page measure prompt — first measure gesture on a
      paper-scale page opens the existing calibration dialog with a
      "Measure without scale" acknowledgement and a per-project
      "don't ask again" setting (gap #14) — PR #352 merged
- [x] **P2**: live measure value badge — draft value near the cursor for
      Segment/Path/Angle measure drafts, reusing the calibrate badge
      painter (gap #13 part 1) — PR #354 merged
- [x] **P3**: %DATE% tokens in custom stamps — render-time expansion of the
      literal token to the stamp's UTC creation date; stored text, validation
      and serialisation untouched (gap #12 part 2) — PR #350 merged
- [x] **P4**: a11y pass over the new P1/P2 widgets (checkbox and dialog
      controls AccessKit-named; painter badges carry no a11y burden)
- [x] **P5**: docs slice — PR #351 merged; **P6**: release step (version bump,
      tag `v0.8.4`, measured tokens) — PR #355 merged

---

### v0.8.5 — Shift-ortho + endpoint snapping for measure drafts

One-feature release train (spec `docs/specs/v0.8.5-release.spec.md`); items
from the ranked gap list are annotated there, not in the 57-feature table.

- [x] **P1+P2**: Shift-ortho + endpoint snap in measure drafts — holding Shift
      constrains Segment-type measure drafts to 0°/45°/90° octants; draft
      endpoints snap to existing markup vertices within 8 logical px with a
      ring marker; snap wins over Shift-ortho; chained lengths share endpoints
      (gap #13 steps 2-3) — PR #359 merged
- [x] **P3**: docs slice — PR #361 merged
- [x] **P4**: release step (version bump, tag `v0.8.5`, measured tokens) — PR #360 merged

---

### v0.8.6 — Image stamps (gap #12 step 3)

One-feature release train (spec `docs/specs/v0.8.6-release.spec.md`); items
from the ranked gap list are annotated there, not in the 57-feature table.

- [x] **P1**: Image stamp variant + picker + render — `StampPreset::Image`
      with base64 PNG/SVG, file picker, thumbnail preview, commit at click
      point (gap #12 step 3) — spec P1 — PR #363 merged
- [x] **P2**: Resize handles on image stamps — reuse v0.4-06 `Corner` +
      `resize_bounds`, aspect-lock default, Shift unlocks — spec P2 — PR #364 merged
- [x] **P3**: a11y + tests pass — four kittests, AccessKit label on loader
      — spec P3 — PR #364 merged
- [x] **P4**: docs slice — spec P4 — PR #365 merged
- [x] **P5**: release step (version bump, tag `v0.8.6`, measured tokens) — spec P5 — PR #366 + hotfix merged

---

## Sequencing rules

1. One Task = one small vertical slice; PR per Task (`.github/PULL_REQUEST_TEMPLATE.md`).
2. Heavy builds/tests run on GitHub Actions; the local machine only runs the
   produced binary for UX testing (guide §4).
3. Percentages move only with evidence.
4. Nothing is "done" until it is implemented, tested, CI-green, and — where it
   affects the UI — tried on the primary platform.
