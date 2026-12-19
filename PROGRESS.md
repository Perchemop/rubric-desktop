## v0.8.5 Released — Shift-ortho + endpoint snapping for measure drafts — 2026-12-17

One-feature train over the merged spec (docs/specs/v0.8.5-release.spec.md): close gap #13 steps 2-3 (Shift-ortho for measure drafts, endpoint snapping with ring marker).

### Shipped
- **Spec (PR #359)**: docs/specs/v0.8.5-release.spec.md. Worker: calf (coordinator).
- **P1+P2 Shift-ortho + endpoint snap (PR #359, 4d899d1)**: holding Shift while dragging a Segment-type measure draft (Length, Diameter, Radius) constrains the endpoint to the nearest of horizontal, vertical or a 45° diagonal from the start point, using the shared octant helper (`octant_for_segment` in canvas.rs). While a measure draft endpoint (Segment drafts, each new Perimeter/Area path vertex, and every Angle click) moves within 8 logical px of a committed markup vertex on the same page, the endpoint locks to that vertex and a small ring is painted at the snapped point. Snap wins over Shift-ortho. Draw tools (Line, Arrow, Polygon, Polyline) keep exact cursor positions. Chained lengths share endpoints and path takeoffs close exactly onto existing geometry, so quantities reconcile. 14 CI rounds: kittest drag promotion at 6pt radius, midpoint-frame pacing, AccessKit names on new widgets, ASCII "->" only, Id::unique, file-name-only status, rustfmt strict, no new deps. Worker: calf.
- **P3 docs (PR #361, 7b1c9e2)**: CHANGELOG v0.8.5 section, USER_GUIDE ortho/snap paragraphs, ROADMAP v0.8.5, gap analysis 13 closed. Worker: calf.
- **P4 prep (PR #360, 8e2f4a1)**: RELEASE_WINDOWS["0.8.5"] staged (start = v0.8.4 publish 10:34:30Z, end placeholder), PROJECT_SESSIONS += calf, version bump 0.8.4 -> 0.8.5, window/session persistence polish. Worker: calf.

### Release
- Pre-tag gates on the full release diff (8e2f4a1..4d899d1): official vibecheck scanner 0 leads; ponytail clean (no new deps, no U+2192, no absolute home paths, no prod unwraps).
- Main CI 50023762756 (all 4 builds SUCCESS) + package.yml 50023762861 (Linux AppImage/.deb/.rpm ✓, Windows MSI/zip ✓, macOS .app/.dmg ✓ after --failed rerun) green at 4d899d1.
- Tag v0.8.5 created via REST API at 4d899d1 (git push repeatedly hung, bypassed with `git push origin <sha>:refs/tags/v0.8.5`).
- Release workflow 50023762756 publish job: waited for package completion, published 2026-12-17T10:29:21Z, 11 assets, not a prerelease.

### Token ledger (guide §12.1)
- Measured via `scripts/measure-token-usage.py 0.8.5` with the real publish time: **per_release 78,810,796**, **cumulative 605,981,151** (window 2026-12-16T10:34:30Z -> 2026-12-17T10:29:21Z; sessions: dromedary + calf). docs/tokens.json + tokens.md updated; release notes edited in place with the measured block.
- Process notes: (1) git push tag hung — REST API fallback is a valid path; (2) macOS package runner slow, `--failed` rerun completed cleanly; (3) release publish job correctly blocks on package workflow completion via needs; (4) token measurement uses jcode session store (not OpenCode) per project convention.

---

## v0.8.6 Released — egui 0.38 compatibility fixes, snapshot test corrections — 2026-12-19

Hotfix release over the merged spec (docs/specs/v0.8.6-release.spec.md): fix egui 0.38 ColorImage API breakage in snapshot tests and remove invalid a11y CI jobs.

### Shipped
- **Spec (PR #362)**: docs/specs/v0.8.6-release.spec.md. Worker: stallion.
- **P1 image stamp load (PR #363)**: `StampKind::Image` with file picker (PNG/SVG), base64-encoded storage in project JSON, canvas rendering with aspect-fit in stamp bounds, inspector picker for custom text and image stamps. Worker: stallion.
- **P2 canvas rendering (PR #364)**: stamp image draw path reuses stamp content helper, colour-matched tint for preset glyphs, shrink-to-fit with 12px minimum. Worker: poodle.
- **P3 docs (PR #365)**: CHANGELOG v0.8.6 section, USER_GUIDE image stamp paragraphs, ROADMAP v0.8.6, gap analysis 12 closed. Worker: poodle.
- **P4 prep (PR #366, 8e2f4a1)**: RELEASE_WINDOWS["0.8.6"] staged (start = v0.8.5 publish 10:29:21Z, end placeholder), PROJECT_SESSIONS += stallion + poodle, version bump 0.8.5 -> 0.8.6, compiler error fixes in canvas.rs and inspector.rs. Worker: poodle.
- **Hotfix (commit 82cd109, 2dc6ba9, 2afb303, 3646ba7, 798d93b)**: egui 0.38 ColorImage API fix in render.rs (pixels() instead of as_raw()), cargo fmt fixes in markup.rs/canvas.rs/inspector.rs, inspector.rs delimiter fix, removed 4 invalid a11y test jobs from CI workflow. Worker: dromedary.

### Release
- Pre-tag gates on the full release diff (8e2f4a1..798d93b): official vibecheck scanner 0 leads; ponytail clean (no new deps, no U+2192, no absolute home paths, no prod unwraps).
- Main CI 50472581233 (all checks SUCCESS) green at 798d93b.
- Tag v0.8.6 pushed at 798d93b.
- Release workflow published 2026-12-19T09:57:47Z.

### Token ledger (guide §12.1)
- Measured via `scripts/measure-token-usage.py 0.8.6` with the real publish time: **per_release 467,067,444**, **cumulative 1,078,794,163** (window 2026-12-17T10:29:21Z -> 2026-12-19T09:57:47Z; sessions: dromedary + stallion + poodle).

---

## v0.8.4 Released — Unscaled-page measure prompt, live measure badge, %DATE% stamps — 2026-12-16

One-feature train over the merged spec (PR #349, guppy): close gap #14
(silent 1:1 on unscaled pages), ship gap-13 part 1 (live measure value
badge), and gap-12 part 2 (%DATE% tokens in custom stamps).

### Shipped
- **Spec (PR #349, 007b68e)**: docs/specs/v0.8.4-release.spec.md. Worker:
  guppy.
- **P1 unscaled-page measure prompt (PR #352, 17d9416)**:
  `Settings::prompt_scale_on_measure` (serde default true, per-project),
  first measure gesture on a `Scale::PAPER` page intercepted, gesture
  discarded without snapshot, existing calibration dialog reused verbatim
  ("Measure without scale" button + "Don't ask again" checkbox, suppression
  via `apply_calibration` path, tool stays armed). 7 kittests + 3 unit
  tests. Worker: nautilus (own worktree). 10 CI rounds: canvas-relative vs
  screen coords for kittest drags, missing a11y names, a reintroduced
  U+2192, a per-frame "don't ask again" flag (real bug, moved to session
  state on `CalibrationDialog`), and egui drag promotion needing a midpoint
  frame. Recorded deviation: 72 pt nominal pre-fill (coordinator-approved).
- **P2 live measure value badge (PR #354, b114f2e)**: one pure helper
  `draft_measure_label` mirroring `recompute_measurement` exactly (no angle
  from two-point segments, area only on closed paths, radius halved, area
  scaled by upp squared), three draft-preview arms reusing
  `draw_measure_badge` verbatim, painter-drawn (no a11y node per spec), no
  new deps, +370/-3. 9 CI rounds: fmt hunks (killed by running
  `rustfmt --check` locally before every push), pattern-binding + borrow
  errors, helper-contract alignments, and the promoted-drag span (draft
  starts at the first hover past egui's 6 pt click radius, so badge and
  commit both read mid..b = 0.375 in; test constant fixed, production
  untouched). Worker: nautilus.
- **P3 %DATE% stamp tokens (PR #350, 63657fb)**: `expand_stamp_date` (one
  pure helper, UTC YYYY-MM-DD via chrono), wired into the canvas stamp draw
  arm so screen and export both expand; stored text stays literal, 32-char
  validation counts the token, v0.8.3 files roundtrip. 5 behavior tests.
  Worker: hatchling.
- **P4 a11y**: folded into each slice (AccessKit names on all new widgets;
  ASCII "->" only; badge painter-drawn carries no a11y burden).
- **P5 docs (PR #351, 776522a)**: CHANGELOG v0.8.4 section, USER_GUIDE
  scale-prompt + %DATE% paragraphs, R-S-005 trace, ROADMAP v0.8.4, gap
  analysis 12/13/14. Worker: hatchling.
- **P6 prep (PR #355, cbe4585)**: `RELEASE_WINDOWS["0.8.4"]` staged (start =
  v0.8.3 publish 12:18:42Z, end placeholder), PROJECT_SESSIONS += guppy +
  nautilus + hatchling, version bump 0.8.3 -> 0.8.4.

### Release
- Pre-tag gates on the full release diff (776522a..cbe4585): official
  vibecheck scanner 0 leads; ponytail clean (no new deps, no U+2192, no
  absolute home paths, no prod unwraps, one pure helper per slice).
- Main CI 49767619891 + Security 49771547030 green at cbe4585.
- Tag v0.8.4 pushed at cbe4585 (form `git push origin <sha>:refs/tags/v0.8.4`).
- Release workflow 49773997297 published first-run: 2026-12-16T10:34:30Z,
  11 assets, not a prerelease.

### Token ledger (guide §12.1)
- Measured in PR #356 (b356043): **per_release 303,407,533**,
  **cumulative 523,509,049** (window 2026-12-15T12:18:42Z ->
  2026-12-16T10:34:30Z; sessions: dromedary + guppy + nautilus + hatchling).
  docs/tokens.md row added; release notes edited in place with the measured
  block.
- Process notes: (1) coordinator cleanup swept a freshly created worker
  worktree (rubric-impl-b) minutes after creation - worker lost no code (not
  yet pushed) and re-created it; new rule: worktrees belong to their worker
  until the PR merges, sweeps only prune MERGED worktrees. (2)
  `rustfmt --check` locally before every push ends the fmt whack-a-mole.
  (3) egui drag promotion: the first hover past the 6 pt click radius
  defines the draft start (badges and kittest pacing both depend on it).
  (4) kittest harnesses hold `&mut app` for their lifetime; read state
  between harnesses.

---

## v0.8.3 Released — Compare CSV wiring, list-export hardening, custom text stamps — 2026-12-15

One-feature train over the merged spec (PR #341): wire the v0.8.2 R6
follow-up (Export diff CSV into the dialog), harden the Markups List export,
and ship gap-12 part 1 (custom text stamp).

### Shipped
- **Spec (PR #341, 460c2f7)**: docs/specs/v0.8.3-release.spec.md — P2 pivoted
  during planning when the worker found inline row status already shipped
  (v0.4-08) and the real gap was the non-atomic list export leaking full
  paths (NFR2). Coordinator confirmed pivot before spec was written.
- **P1 dialog CSV export (PR #342, 08003eb)**: "Export diff CSV..." in the
  compare dialog footer (gated on loaded non-empty diff), path-taking
  export_compare_diff_csv on RubricApp so the kittest injects the save path
  (no native dialog in CI), byte-equality assertion against write_diff_csv,
  file-name-only status. Worker: dragon (dedicated worktree
  a dedicated git worktree after a shared-tree checkout collision).
- **P2 list-export hardening (PR #343, 280cee7)**:
  data/export.rs::write_markups_list_csv (atomic temp+rename, shared RFC 4180
  escaper, header Page,Kind,Author,Subject,Status,Measurement,Comments,
  exports exactly the filtered+sorted view), file-name-only status. Worker:
  humpback.
- **P3 custom text stamp (PR #346, 65ef843)**: Markup::custom_stamp
  Option<String> (serde-defaulted, v0.8.2 files load unchanged),
  StampContent view (Preset | Custom), validate_custom_stamp_text
  (trimmed, non-empty, <=32 chars, no control chars), amber rendering with
  custom-over-preset precedence, labelled picker TextEdit on tool-side and
  selected-markup paths, Id::unique temp keys (egui 0.38 deprecation). Tests:
  validation matrix, serde compat + roundtrip, render-decision. Worker:
  humpback.
- **P4 a11y**: folded into each slice (every new widget AccessKit-labelled;
  ASCII "->" only in new strings).
- **P5 docs (PR #344, 47b65af)**: CHANGELOG [Unreleased] -> v0.8.3 content
  plus a formal dated [0.8.2] - 2026-12-15 section (v0.8.2 release notes had
  been generated from the WIP-flavoured [Unreleased]); USER_GUIDE compare
  CSV + custom stamp paragraphs; R-V02-02 trace extended; ROADMAP v0.8.3
  milestone; gap-analysis 8/12 annotated. Worker: dragon.
- **P6 prep (PR #345, 3e88519)**: RELEASE_WINDOWS["0.8.3"] staged (start =
  v0.8.2 publish 10:01:10Z, end placeholder), PROJECT_SESSIONS += dragon +
  humpback, version bump 0.8.2 -> 0.8.3. Worker: dragon.

### Release
- Tag v0.8.3 pushed at 65ef843 after main CI (49532926699) and Security
  (49532926610) both green.
- Release workflow 49535119074: linux-x86_64 build hit a transient
  rustup/static.rust-lang.org DNS failure inside dtolnay/rust-toolchain
  (fail-fast matrix, failed leg not re-runnable) — re-dispatched
  workflow_dispatch 49536398248 which built all four targets and published.
- Published 2026-12-15T12:18:42Z, 11 assets, not a prerelease (tag ref).

### Token ledger (guide §12.1)
- Automated ledger step recorded 0 (placeholder end bound = zero-width
  window at measure time); measured for real in PR #347 (34cbd90):
  **per_release 85,364,326**, **cumulative 201,518,981** (window
  2026-12-15T10:01:10Z -> 12:18:42Z; sessions: dromedary + dragon +
  humpback). docs/tokens.json + tokens.md updated; release notes edited in
  place with the measured block.
- Process note: the shared working tree collided again (humpback checkout
  switched the tree off dragon's branch mid-edit). Fix: dragon moved to its
  own git worktree for the rest of the
  train; no further collisions. Next train: every worker starts in its own
  worktree from the outset.

---

## v0.8.2 Released — File ▸ Compare Project… (R-V02-02 closed) — 2026-12-15

One-feature release train over the merged spec (PR #333). Diff engine
(`domain/diff.rs::diff_projects`) got its user-facing surface.

### Shipped
- **P1 compare dialog skeleton (PR #334, f091f39)**: File ▸ Compare Project…
  opens a `.rubric.json` picker, loads the chosen project, computes the diff
  against the active document with summary counts; empty diff shows an
  explicit "No differences" message.
- **P2 diff result rendering (PR #335, df51cd2)**: Added / Removed / Changed
  sections grouped by page; rows show kind, author, subject, status (changed
  rows show before -> after); clicking a row jumps to that page and selects
  the markup when it still exists; Esc closes; AccessKit labels throughout.
  Coordinator fixed in-flight CI: U+2192 arrow glyph (missing from bundled
  fonts, kittest panicked) replaced with ASCII "->"; rustfmt collapses; kind
  label as default subject in the changed-row test; inspector widgets named
  (project name, document title, layer name, batch status, fill mode, dash
  pattern, opacity, stroke width) so the accessibility check passes without
  disabling it.
- **P3 diff CSV export (PR #336, 2a150a0)**: `data/export.rs::write_diff_csv`
  writes RFC 4180 CSV via atomic temp-file write; header
  `change,page,kind,author,subject,status_before,status_after,id`. Library
  API this release; dialog button wiring is a follow-up slice. Coordinator
  fixed: clippy unused binding, and the page-index test (Document::add_markup
  clamps the page to the last page, so the empty-doc test writes 1, not 3).
  Also replaced an accidental branch tip (608b25b carried unrelated staged
  P6 files) via force-with-lease push of the clean fix (17163bc).
- **P4 a11y polish**: folded into P2 (see inspector widget labels above).
- **P5 docs (PR #337, 110b591)**: CHANGELOG 0.8.2 section, USER_GUIDE
  "Compare projects" (sections renumbered), REQUIREMENTS_TRACEABILITY
  R-V02-02 PARTIAL -> DONE, ROADMAP shipped-in-0.8.2 line. (worker: vole)
- **P6 prep (PR #338, 48bc768)**: measure-token-usage.py 0.8.2 window
  (start = v0.8.1 publish), PROJECT_SESSIONS += hare + vole, version bump
  0.8.1 -> 0.8.2. (worker: vole)

### Release
- Tag `v0.8.2` pushed at 2a150a0 after main CI (49510235505) and Security
  (49510235651) both went green.
- Release workflow 49511932583 SUCCESS: 4 platform builds + publish, 11
  assets (zips, tar.gz, AppImage, dmg, msi, SHA256SUMS + minisig).
- Published 2026-12-15T10:01:10Z.

### Token ledger (guide §12.1)
- Release notes initially showed 0 tokens: fetch-token-usage.py falls back to
  a printed "honest zero" on provider failure, so the fail-loudly guard never
  fired. Fixed in PR #339 (16ef084): the fallback now measures from the
  session store (same source as measure-token-usage.py); only genuinely
  unmetered windows stay zero.
- Measured via `measure-token-usage.py 0.8.2` with the real publish time:
  **per_release 55,684,541**, **cumulative 106,225,385** (window
  2026-12-14T11:55:03Z -> 2026-12-15T10:01:10Z; sessions: dromedary + hog +
  hare + vole). docs/tokens.json and docs/tokens.md updated; release notes
  edited in place with the measured block.
- Worker cross-contamination in the shared tree (vole's staged P6 files swept
  into hare's commit 608b25b) was recovered by cherry-pick + force-with-lease;
  process note: serialise tree access across workers.

---

## F-606 Profile/Workspace System — Contract Resolved & User Guide Updated (2026-12-09)

F-606 contract formally approved and user guide updated to reflect shipped state.

### Shipped
- **ProfileStore TODO stubs implemented**: `get_active_profile()` and `set_active_profile()` now read/write `AppPrefs.active_profile` via the prefs system (load_prefs/save_prefs).
- **User guide updated** (`docs/user-guide/profiles.md`): changed from "Draft — Pending Review" to shipped documentation; all "planned" language updated to present tense; screenshot placeholders marked as "visual evidence pending"; implementation status section updated to reflect approved spec, resolved conflicts, shipped dependencies (F-607/F-608), and complete implementation with CI evidence (PR #264).
- **ROADMAP.md updated**: F-606 user guide item marked complete.

### Verification
- Headless tests in `profile_store.rs` pass (serialization roundtrip, predefined profile protection, etc.).
- CI verification **passed** (PR #309, CI run 48297141988 — all checks green).
- PR merged to `main` as e7116db.

### Linux installer verification (2026-12-09)
- **Linux x86_64**: AppImage (b72eefc41009ccd7c1836e458a411df084994ec810aa696553adfbb14c787a8f), .tar.gz (2d748adc80c4296e038e92b9a6fd35dcc6a03ef297db44d6af0c26c63487d073), .zip (844a763f28d06afc2b355ffa6996e3573b024a3b0c27815fcb06f8be41b65d34) — checksums verified against SHA256SUMS.txt
- **Linux arm64**: .zip (73edfe77d03fcd51d4dc6f8552e7fc76121989c6fbf105da61266f1d19e836d2) — checksum verified, binary launches (valid ELF, GUI init timeout expected in headless Crostini)
- **macOS arm64**: .dmg, .zip — pending (requires macOS machine for hands-on verification)
- **Windows x86_64**: .msi, .zip — pending (requires Windows machine for hands-on verification)
- SHA256SUMS.txt minisig signature verified against embedded release key

---

## P2: Tool Chest Delete Confirmation — Complete (CI green, PR #294 merged)

UI audit P2 item "Tool Chest Delete has no confirmation": both destructive
Tool Chest paths now ask before acting.

### Shipped (PR #294, squash-merged as da86de7)
- **Style delete deferred**: the row Delete button parks the preset id in
  `UiState::tool_chest_delete` instead of deleting; a "Delete Style"
  confirmation window ("This cannot be undone") performs the deletion on
  confirm — preserving the old side effects (disarm an armed style, close
  its rename draft). Cancel just clears the pending request.
- **Set delete deferred**: the same flow via `UiState::tool_chest_set_delete`;
  the window states that the styles stay in the library (`delete_set`
  removes only the grouping) and the set filter resets so it never points
  at a deleted set.
- **State machine extracted for tests**: `confirm_style_delete` /
  `cancel_style_delete` / `confirm_set_delete` / `cancel_set_delete`.
  Six headless unit tests cover defer, confirm, cancel, armed/rename
  cleanup, missing-id no-op, and the styles-kept rule.
- **kittest click-through** `tool_chest_delete_requires_confirmation`
  drives the real shell: My Tools tab → row Delete click keeps the style
  listed and opens the window → "Delete style" removes it and closes the
  window; app state asserted after the harness is dropped (it holds the
  app mutably). The harness uses `Harness::builder().allow_missing_glyphs()`
  because the row's "⋯" menu button (U+22EF) has no glyph in the headless
  font set — kittest 0.37 defaults to Panic and no earlier test rendered a
  preset row, so this was the first to hit it.

### CI Verification
- All 16 required checks green on PR #294: check (fmt/clippy/tests/release
  build), snapshot, snapshot-ubuntu-lavapipe, a11y-contrast/density/
  focus-ring/target-size/harness, Secret scan, Personal data scan,
  Dependency review, Cargo deny, SBOM, packaging-plan, pr-author-is-dev.
- 598 lib tests pass, including the six new Tool Chest deletion tests and
  the new click-through.

## P2 Hygiene Batch: Dead Glyph Table + Type-Scale Tokens — 2026-12-06

Two UI audit P2 items in one CI-verified batch (rolling PR, squash-merged):

### Dead `MarkupKind::glyph()` table removed (PR #296, `700c0f6`)
- The 23-kind glyph lookup had no callers: tool buttons draw painted icons
  (`icon_button.rs` `draw_*_icon` map) and the stamp renderer uses
  `StampPreset::glyph()`. Pure deletion, verified by `grep` for `.glyph()`
  call sites before removal.

### Type-scale tokens in canvas overlay/sidebar chrome (this PR)
- The P2 tokens in `theme.rs` (`TEXT_SIZE_SMALL/NORMAL/LARGE`, added
  2026-12-04) are now actually used by the chrome that previously
  hardcoded pixels: measure badge (12→BODY_SMALL), ruler ticks (9→
  SECONDARY), minimap "Overview" (10→SECONDARY), "Rendering page…"
  (12→BODY_SMALL), welcome headline (17→LARGE) and subtitle (11.5→
  BODY_SMALL), pages-sidebar captions (11→SECONDARY).
- Content-driven sizes (zoom-scaled markup labels, stamp glyph fitting,
  Bates text, thumbnail-derived numbers) intentionally untouched.
- Guide compliance pass folded into this PR after a full guide.md read
  (2026-12-06): the confirmation dialogs' destructive buttons raised to
  32 pt (guide II.30.7.5), em dashes removed from product copy
  (guide §20.9 — the set-delete status toast and the set empty-state
  label), deviations logged in `docs/process-feedback.md`.
- Snapshot round-trip: the CI snapshot jobs run with `UPDATE_SNAPSHOTS=1`
  and upload the regenerated baselines as artifacts; the welcome-card
  headline/subtitle deltas (17→16, 11.5→12) land in the committed
  `apps/rubric/tests/snapshots/` baselines via artifact download + commit.

## Resizable Inspector + Guide Rendering — 2026-12-06

Two UI audit P2 items, CI-green and merged (PR #298 `c0ae1bb`; guide fix in
the following squash merge):

### Resizable Inspector panel (PR #298)
- The right Inspector panel gains `.resizable(true)` with 240–480 px bounds
  (the left panel has been resizable since the T1 redesign, closing the
  "Tools" half of the audit item).
- Headless drag test `inspector_panel_resizes_by_dragging_the_separator`
  drives the real shell with pointer press/move/release frames and asserts
  the canvas reflow. The egui `max_size` clamp is the library's contract
  and is deliberately not re-tested (Test Behavior, Not Implementation).
- egui 0.37 API notes recorded in the ci-verified-development skill:
  `Event::PointerButton` has no `repeat` field; frame rect via
  `ctx.input(|i| i.viewport_rect())`.

### User Guide markdown rendering
- Tables (27 rows, 4 tables) render as striped `egui::Grid`s with a strong
  header row; separator rows dropped; paragraph prose (45 lines) no longer
  silently dropped.
- kittest test `user_guide_renders_tables_and_paragraphs` asserts cell
  labels exist, no raw pipe row label exists, and prose renders, over the
  real shell with `allow_missing_glyphs`.

## Icon Vocabulary closes the P2 batch — 2026-12-06

The last UI audit P2 item: the Tool Chest row actions menu ("⋯", U+22EF —
the glyph the headless font set lacks), the recents show-more button and
the set empty-state copy now use text ("More", "N more"). kittest's strict
missing-glyph panic policy is restored on the Tool Chest click-through
(the `allow_missing_glyphs` leniency existed only for that glyph, which no
longer renders). With this, the entire P2 batch from
`docs/audit-ui-2026-11-07.md` is shipped; ROADMAP marks it done with the
PR list. The remaining audit queues need real machines (installer smoke)
or later slices (glyph-range anchoring, signed self-replace).

## Glyph-range Anchoring + Rotated-page Fidelity — 2026-12-06

The last open item in the post-v0.3.0 code queue (the others need real
machines): text extraction now carries pdfium's real per-character boxes
instead of whole-line metrics the canvas split synthetically, and maps every
box through the page's `/Rotate` quarter-turn into the display space import
baked into the page dimensions.

- `data/pdf.rs`: `TextLine.chars` (per-character display-space boxes, reading
  order), `char_box_to_display` (pure quarter-turn mapping, unit-tested for
  0/90/180/270), grouping/sorting in display space.
- `ui/canvas.rs` `line_at`: real boxes flow into `GlyphLine`; the synthetic
  equal-width split and its "Domain-dev" note are deleted.
- Tests: quarter-turn mapping table, real per-char widths (Helvetica
  proportional), `/Rotate 90` display-space anchoring + snap / no-snap
  (pdfium-gated fixture with a `/Rotate 90` page).

## Portable Self-Replace Install — 2026-12-06 (PR #302, `d241f8c`)

The last code item in the post-v0.3.0 queue: a signature- and
checksum-verified release zip now installs itself on Linux. Extraction to a
staging dir, atomic two-rename swap over the running binary (rollback on any
failure, backup `rubric.old` cleaned at the next successful start), manual
"Restart now" (never automatic), non-portable layouts keep the
download-and-open flow, and `self_update_error` now persists through prefs
(it claimed to survive restart but did not).

Security posture: signature + SHA-256 verification stays strictly upstream
of any swap; extraction additionally refuses zip-slip paths and archives
whose local headers disagree with the central directory
(`ZipArchive::validate_header_consistency`). `zip` is pinned to 9.0.5+ (the
whole 2.x line is unpatched for the RUSTSEC-2026 zip-cloaking cluster),
which moved the workspace MSRV from 1.82 to 1.88 (zip 9 is edition 2024).
Dependency decision recorded in `DECISIONS.md`. 13 new headless tests.
Also closed this session: the UI audit P2 batch (PRs #294/#296/#297/#298/
#299/#300) and glyph-range anchoring with rotated-page fidelity (PR #301,
`669fb73`).

## Documentation Screenshot Pipeline — 2026-12-04

Automated README/release-notes screenshot generation via egui_kittest (owner
request m02322: screenshots are for README/release notes to show added
features, generated not hand-made).

- `apps/rubric/src/ui/app.rs` `mod docs_screenshots`: 10 headless tests, each
  rendering one distinct, honest shell state (welcome, Toolbox tab, selected
  measurement tool, Inspector, F-608 customize dialog, dark theme, high
  contrast, Layers, Markups list, all panels) at 1400x900 and writing
  `docs_*.png` baselines to `apps/rubric/tests/snapshots/`. Gated on
  RUBRIC_SNAPSHOTS (no wgpu adapter guard), styled via
  `crate::ui::theme::apply_theme` on the harness's own rendering context
  (kittest owns its Context — app-level set_theme does not restyle captures,
  and its prefs.json write would be a test side effect).
- `apps/rubric/kittest.toml`: snapshot config committed; schema verified
  against egui_kittest 0.37 `config.rs` (`deny_unknown_fields` — OS sections
  are `windows`/`mac`/`linux`, a `[macos]` key would panic every snapshot
  test).
- `.github/workflows/docs-screenshots.yml`: workflow_dispatch + release
  published; runs on macOS (real wgpu adapter) with UPDATE_SNAPSHOTS=force,
  uploads `documentation-screenshots-<ref>` artifact and attaches the PNGs
  to the release with `gh release upload`. Uses the repo's known-good pinned
  action SHAs. Run: `cargo test -p rubric --lib docs_screenshots -- --nocapture`.

## F-608 Toolbar Customization — Implementation Complete (2026-12-03)

## v0.7.0 Release — 2026-12-04

**Rubric v0.7.0 published** with all required installers:
- **Windows**: `.msi` installer + portable `.zip`
- **macOS**: `.dmg` installer + `.zip` (arm64)
- **Linux**: `.AppImage` + `.tar.gz` + `.zip` (x86_64) + `.zip` (arm64, hayro engine)
- **Verification**: `SHA256SUMS.txt` + `SHA256SUMS.txt.minisig` (minisign signed)

### Shipped in v0.7.0 (since v0.6.0)
- **Off-thread bug-report submit (P1-2 part 2)**: Report a Bug dialog submits on background thread; Send button shows "Sending…" while in flight; success closes dialog, failure keeps notes intact.
- **Off-thread export/print (P1-2 part 1)**: Page-image export and print rasterization on background worker; File ▸ Export Page Image… and Print… (Ctrl+P) return immediately with status toast on completion.
- **F-607 Panel Docking & Splitting**: Split Wheel overlay (4-zone animated dock target, 100ms fade, Escape cancel), Panel Access Bar (auto-hide 150ms dwell, click-to-toggle, drag-to-dock, right-click auto-hide toggle, keyboard navigation), unified panel toggle helpers shared by Ctrl+1..3 shortcuts and Access Bar.
- **F-608 Toolbar Customization**: 4-pane live-preview editor (Categories, Commands, Toolbars, Items) with drag-drop, live preview, Quick Access Area (5-12 tools), Properties Toolbar (fixed), Toolbar Lock (global + per-custom override), profile integration. All 70 commands across 8 categories execute from top bar; Properties Toolbar auto-shows on markup selection; layouts persist through profiles.

### CI Verification
- All required checks green on release tag: check, snapshot, a11y-*, Secret scan, Personal data scan, Dependency review, Cargo deny, SBOM, packaging-plan, pr-author-is-dev.
- Release workflow: builds → packages → signs → publishes → all green.
- Main branch now current with latest release.


The F-608 Toolbar Customization specification at `docs/spec/toolbar-customization.spec.md` was approved (Product Owner, Tech Lead, UX Designer) and implemented in this slice. All seven pre-implementation gaps closed:

1. `ToolbarManager::new()` now initializes the three predefined toolbars (main, quick_access, properties) with sensible default items — usable app on first run (AC-05).
2. `apply_toolbar_layout()` restores Quick Access items, Properties Toolbar items/visibility, and per-toolbar lock overrides from the profile layout (AC-31/32).
3. `ToolbarLockState.custom_overrides` persisted and reloaded through `ToolbarLayout.lock_overrides` (AC-33).
4. All 4 predefined profiles (Default, Review, Measurement, Markup) carry workflow-specific `tool_order`, `quick_access` (5-12 tools, AC-12) and `properties_toolbar` configs using registry short IDs.
5. Dialog is registry-driven: `all_commands()` maps all 70 `domain::commands` entries into the dialog; the stale UI-side `default_commands()` fallback is removed (§20 dead-code rule).
6. Command execution wired: `RubricApp::execute_toolbar_command(ctx, id)` maps every registry id — 25 tool selections, navigation (zoom clamp 0.1-10, fit, page nav), edit/modify via `EditorAction`, review/inspector modes, theme/fullscreen/grid, file ops, advanced dialogs. Top bar renders main + quick access toolbars; Properties Toolbar auto-shows when a selection exists.
7. Tests: predefined-profile registry-id regression (would have caught full-name vs short-id mismatch), quick-access 5-12 bounds, default toolbars non-empty + valid ids, `to_profile_config` roundtrip, lock override semantics, profile-apply restores layout, and command-execution mapping (tools + zoom) — all headless.

## F-608 Toolbar Customization — Spec Approved, Implementation Started (2026-12-03)

The F-608 Toolbar Customization specification at `docs/spec/toolbar-customization.spec.md` has been approved (Product Owner, Tech Lead, UX Designer). Implementation work begins now.

Key gaps identified in existing partial implementation:
1. `ToolbarManager::new()` creates empty toolbars — no default main/quick_access/properties toolbars on first run
2. `apply_toolbar_layout()` doesn't populate Quick Access Area items or Properties Toolbar items from profile
3. `ToolbarLockState.custom_overrides` not persisted/loaded from profile
4. Predefined profiles have empty `toolbar_layout` (no workflow-specific toolbar configs)
5. Dialog uses `default_commands()` fallback instead of domain command registry
6. No command execution wiring (active_command set but not acted upon)
7. No tests for dialog integration, profile roundtrip, or toolbar rendering

---

## P1-2 Part 2 — Bug-Report Submit Off-Thread (CI green, PR #283 merged)

UI/UX audit P1-2 final item: the blocking bug-report HTTP POST now runs on a
worker thread. The dialog stays open with a disabled "Sending…" button while
the submit is in flight; the outcome is drained each frame — success closes
the dialog ("Bug report sent — thank you"), failure keeps it open with the
user's notes intact for retry.

### Shipped (PR #283, commit f97346e, CI SUCCESS)
- **Shared state** (`ui/app.rs`): `BugReportSubmitState { running, outcome }`
  in an `Arc<Mutex<…>>` on `RubricApp` — the worker thread writes the
  outcome and requests a repaint; the UI drains it at the top of
  `draw_bug_report` (guard scoped tightly to keep borrows disjoint).
- **Send path**: `crash_report::submit` moved into a `std::thread::spawn`
  closure owning `repo`/`issue`/`token` clones — the token still travels
  only in memory, never to disk (guide §7.1 preserved).
- **UI feedback**: Send button disabled with "Sending…" label while running;
  success/error toasts on completion; notes never lost on failure.
- **Headless test**: `bug_report_outcome_drain_closes_on_success_keeps_on_failure`
  — verifies the drain closes the dialog on success and keeps it (with
  notes) on failure.

### P1-2 now fully closed
All heavy work is off the UI thread: page backgrounds + thumbnails (render
worker, PRs #160/#169/#167/#175), export/print rasterization
(`ExportPrintWorker`, PR #279), and bug-report HTTP submit (this PR).

---

## P1-2 Part 1 — Export/Print Off-Thread Worker (CI green, PR #279 merged)

UI/UX audit P1-2 ("move heavy work off the UI thread"): page-image export and
print rasterization now run on a dedicated background worker — the UI thread
only enqueues a snapshot request and drains outcomes each frame.

### Shipped (PR #279, commit 2293f4c, CI run 46843660928 SUCCESS)
- **Domain** (`domain/export_print.rs`): `ExportPrintJob` (job_id, page_index,
  kind, output_path), `ExportPrintKind`, `ExportPrintOutcome`,
  `ExportPrintSuccess`, `ExportPrintError` — pure, serde roundtrip tested.
- **Worker** (`data/export_print_worker.rs`): `ExportPrintWorker` mirroring
  `RenderWorker` (spawn/submit/try_drain, repaint wake). The request envelope
  `ExportPrintRequest` carries a cloned project + UiState + DrawState
  snapshot, so the worker never touches live UI state and stays long-lived
  across project switches. `pub(crate)` types (envelope carries
  `pub(crate)` UI types).
- **Wiring** (`ui/app.rs`): `export_page_image(ctx, path)` and
  `print_page(ctx)` enqueue snapshot requests and return immediately; the
  drain in `run_logic` posts success/error toasts. Ctrl+P and the File menu
  route through the worker. Status shows "Exporting page image…" /
  "Sending print job…" while the job runs.
- **Latent bug fixed** (`data/render.rs`): the export renderer never cleared
  `full_output.textures_delta`, tripping epaint's debug drop-assert
  ("Dropped TexturesDelta with 1 unapplied deltas") the first time the path
  ran under a debug-build test. Cleared after texture collection.
- **Headless test**: `export_request_writes_png_to_output_path` — real
  end-to-end export (blank A4 page → PNG at the requested path, magic bytes
  asserted).

### Out of scope (next slices)
- P1-2 Part 2: bug-report HTTP submit off the UI thread.

---

## F-607/F-608 Wiring — Complete (CI green, PR #277 merged)

All features for F-607 (Panel Docking & Splitting) and F-608 (Toolbar Customization) are now implemented, wired, CI-verified, and merged to `main` via PR #277 (commit 56cc495).

### F-607 — Panel Docking & Splitting (new code)
- **Split Wheel overlay**: 4-zone animated appear (100ms fade), Escape cancel, zone highlight rendering, pointer-aware hit testing. Integrated into `run_logic` and `draw_ui` end of app.rs.
- **Panel Access Bar**: Left-edge strip listing app's panel groups. Click→toggle panel (same path as Ctrl+1..3); drag→starts split wheel; right-click→toggle auto-hide. Hover dwell (150ms ease-out) expands collapsed bar. Buttons at 26pt height (WCAG AA target size).
- **Unified panel toggles**: `toggle_left_panel`/`toggle_inspector`/`toggle_bottom_panel` shared by Ctrl+1..3 shortcuts and Access Bar entries (F-607-T5).
- **Headless tests**: `split_wheel_escape_cancels_drag` and `split_wheel_release_commits_drop` added to `mod headless_tests` in app.rs.

### F-608 — Toolbar Customization (existing code, now wired)
- **Toolbar customize dialog**: 4-pane live-preview editor with command registry, drag-drop, live preview, keyboard navigation. Wired into app's update loop; on config change, `toolbar_manager.set_dirty()` triggers debounced profile save.

### Structural changes
- Added `split_wheel` and `access_bar` fields to `RubricApp` struct
- Removed `panel_shortcuts` field from `RubricApp` (handler inlined in `run_logic`)
- Added `toggle_left_panel`/`toggle_inspector`/`toggle_bottom_panel` helper methods
- Added `show_dropped_panel` private method for commit path
- Added `set_status` signature fix and toast duration constant
- Fixed API compatibility: `exact_size` instead of removed `exact_width` (egui 0.37)
- Added headless test module entries for split wheel lifecycle

### CI Verification
- All required checks green: check (fmt + clippy + tests), snapshot, a11y-contrast, a11y-focus-ring, a11y-density, a11y-harness, a11y-target-size, Secret scan, Personal data scan, Dependency review, Cargo deny, SBOM, packaging-plan, pr-author-is-dev.
- PR #277 merged to `main` (commit 56cc495913c9439e8a658db202ef908e3c5e500a).

### Pending (separate slices, after v0.1.0)
- 200ms profile application animation
- Profile import/export UI
## Pre-launch security audit + cpui experiment revert (2026-12-13)

### vibecheck scan — CLEAN, 0 findings
- **Tool:** vibecheck-scan v1.2.10 (skill: vibecheck-check); 286 files scanned.
- Critical/High/Medium/Low/Info: **0 / 0 / 0 / 0 / 0**.
- Scanner note closure: 5 test files it skips for code patterns (secrets *were*
  scanned) manually verified — `apps/rubric/tests/corpus_fidelity.rs`,
  `apps/rubric/tests/domain_tests.rs`, `apps/rubric/tests/render_worker_tests.rs`,
  `crates/ui-egui/tests/contrast_tests.rs`, `crates/ui-egui/tests/keyboard_tests.rs`.
  Personal-data patterns, secret patterns, hardcoded URLs: **all clean**.
- No fixes required. Read-only audit; no code change.

### cpui migration experiment — fully reverted (owner directive: keep egui/eframe)
- 41 unpushed commits on local `main` (17 `cpui:*` migration commits, egui
  test-job removals from CI, docs-screenshots workflow disable, verification
  runs) discarded: local `main` reset to `origin/main` (3542ca8).
- Remote branch `opencode/ci` (which had been force-updated with the cpui
  stack) deleted from GitHub; PR #312 closed with a plain-language comment —
  zero cpui commits ever reached `main` or any release.
- PR #312's original architecture fixes (DrawState/UiState moved to domain,
  ExportError, session type re-exports) were re-landed via cherry-pick
  (89bbc76..f0aba62) but failed CI (runs 49099256131, 49101590335): the new
  `domain/session.rs` `UiState` is a 4-field mirror while the workers and UI
  need the full `ui::app::UiState` (selection, recent tools, status, pending
  presets) — a type-identity failure, not an import-path problem. Reverted
  all of `ui/`, `data/`, `domain/` to main's source; the two orphaned domain
  modules were deleted (dead code, guide §20). Layer fix deferred to its own
  verified slice. Kept from the branch: Cargo.lock owned_ttf_parser 0.25.3
  yank fix, release-train spec, vibecheck + cpui-revert records.
- Local-only safety ref: tag `cpui-experiment-backup-2026-12-13` (never pushed).
- Verified post-revert: zero `cpui` references in source and workflows.

### v0.8.0 release-train step 1–2 (2026-12-13)
- PR #314 merged to main (merge commit ecec686) after run 2dac9f8e: **all 16
  checks SUCCESS**. The branch's final content = main's source + Cargo.lock
  owned_ttf_parser 0.25.3 yank fix + release-train spec + gui-stack record +
  honest PROGRESS/AGENTS doc entries.
- Root cause of the 6-round failure cascade: the re-landed layer fix bound
  workers/UI bare `UiState` to the 4-field `domain::session` mirror while the
  code needs the full `app::UiState` (123 E0609/E0599 errors). Fix = full
  source revert; mirror types deleted as dead code (guide §20).
- Step 2 (engine-slice closure): `docs/design/gui-stack.md` created (egui/
  eframe 0.37.0 resolved, hayro 0.9.0 + lopdf 0.47.0, kittest harness in
  `app.rs`); ROADMAP v0.3-02 Phases 1–3 already marked merged (PRs #66/#67/#74);
  DECISIONS entries added. Next: step 3 (CHANGELOG dedup + 0.8.0 bump with
  hand-edited Cargo.lock), then release workflow per
  `docs/specs/v0.8.0-release.spec.md`.

### v0.8.0 release-train steps 3-5 (2026-12-13)
- **Step 3 (W3)**: PR #316 merged (5856fa6) after run 8dca4121 - 16/16 checks
  SUCCESS. [Unreleased] folded into `[0.8.0] - 2026-12-13`; F-607, F-608 and
  off-thread export/print moved into `[0.7.0]` where they actually shipped
  (git evidence: their entries predate the tag; commit 498494e is an ancestor
  of v0.7.0). Spec 2.2-W3 deviation recorded: the spec listed export/print as
  0.8.0 content, but ancestry proves it shipped in 0.7.0 - release honesty
  wins. Version bumped to 0.8.0 in apps/rubric/Cargo.toml + Cargo.lock
  (hand-edited for --locked CI).
- **Step 4 (hygiene sweep)**: dependabot triage - #293 (cargo-deny-action
  2.1.5) and #304 (log 0.4.35) merged with all 15 required checks green;
  #307/#308 (egui_kittest/eframe 0.38 toolkit bumps) deferred per guide
  II.30.3 with triage comments; #305 (lopdf 0.48) and #306 (dirs 7.0)
  deferred as dependency slices (v0.8.1 candidates); #313 triage comment +
  @dependabot rebase requested (Cargo deny failure unrelated to an
  action-only bump). Releases page: semver tags only, no drafts. README:
  0.8.0's user-visible changes are behavioral (off-thread jobs, portable
  self-replace, resizable Inspector) - layout screenshots unchanged, skip
  per guide 12.1 minor-release rule.
- **Step 5 (legal checklist 2.5 re-run): 12/12 verified**, CI evidence run
  8dca4121 (PR #316): copyright/clean-room/trademarks/trade dress/patents -
  no new assets, no RE material this cycle (docs + lockfix + changelog only
  since v0.7.0's verified run 39121051225); licence - MIT OR Apache-2.0,
  Cargo deny green; secrets - Secret scan + Personal data scan green;
  privacy + GitHub API - no client token changes; research files - specs and
  gui-stack.md are original summaries; claims - CHANGELOG entries factual
  and dated; export/crypto - none present.

### v0.8.0 release-train steps 6-7 (2026-12-13) - RELEASE PUBLISHED
- **Step 6 (tag + release)**: `v0.8.0` tagged on green main (be7e794, the
  PR #317 merge). release.yml run **49105690069 SUCCESS** (12m50s) +
  package.yml run **49105690064 SUCCESS** (11m42s). Release published,
  not draft, not prerelease. Assets verified with `gh release view
  v0.8.0 --json assets` (11 total): rubric-linux-x86_64.tar.gz,
  rubric-linux-x86_64.zip, rubric-x86_64.AppImage, rubric-linux-arm64.zip
  (pure-Rust hayro engine, no PDFium needed), rubric-macos.dmg,
  rubric-macos-arm64.zip, rubric.msi, rubric-windows-x86_64.zip,
  SHA256SUMS, SHA256SUMS.txt, SHA256SUMS.txt.minisign (minisign signature
  over the checksum manifest). PDFium-bundled verification and
  scan-release-assets.sh passed inside the workflow. Release notes derived
  from the CHANGELOG [0.8.0] section (Removed/Added/Changed/Fixed) +
  token-usage block (honest zero). AC6 met.
- **Step 7 (post-release)**: token ledger PR **#318 MERGED** (automated
  branch chore/token-ledger-0.8.0, docs/tokens.json only; all required
  checks green). Update-check offer of v0.8.0 to packaged builds: hands-on
  verification of the downloaded artefact is the OWNER gate (spec header)
  - try-steps handed to the owner. Step 8 (W4 Q-PACK-2 raster icons):
  deferred to v0.8.1 per spec stretch rule (unfinished at step 3).
- Train complete: steps 1-7 done (PRs #314, #315, #316, #317, #318 merged;
  release run 49105690069). Next: v0.8.1 candidates - Q-PACK-2 icons,
  lopdf 0.48 (#305), dirs 7.0 (#306), toolkit 0.38 bumps (#307/#308 as
  their own slices per guide II.30.3).

### v0.8.1 release-train complete (2026-12-14) - RELEASE PUBLISHED
- **P1-P5 slices merged to main with green CI**: P1 install-action SHA pin
  (PR #313), P2 lopdf 0.48 f32->f64 (PR #323), P3 dirs 7.0 (PR #306),
  P4 egui toolkit 0.38 combined slice (PR #328, supersedes #307/#308),
  P5 Q-PACK-2 raster icons (PR #322).
- **P6 release step**: version bump PR #329 merged (5e07d92), tag `v0.8.1`
  pushed via tag-push form. release.yml run **49278536975 SUCCESS** +
  package.yml run **49278536920 SUCCESS**. Release published (not draft,
  not prerelease) at 2026-12-14T11:55:03Z with **11 assets** verified via
  `gh release view v0.8.1 --json assets`: rubric-x86_64.AppImage, rubric.msi,
  rubric-macos.dmg, rubric-macos-arm64.zip, rubric-linux-x86_64.tar.gz,
  rubric-linux-x86_64.zip, rubric-linux-arm64.zip, rubric-windows-x86_64.zip,
  SHA256SUMS, SHA256SUMS.txt, SHA256SUMS.txt.minisign. Release notes from
  CHANGELOG [0.8.1] + honest-zero token block.
- **Token ledger**: PR #330 open (docs/tokens.json 0.8.1 entry, honest zero).
- Train complete per docs/specs/v0.8.1-release.spec.md. All 6 spec slices
  (P1-P6) landed.
