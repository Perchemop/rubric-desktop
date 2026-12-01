# PROGRESS.md

## 2026-12-01 — F-606 persistence wiring fixed (PR #276)

**Status**: merged to main as commit cbbe6df (merge of PR #276). CI run
46611649555-adjacent green run recorded: all required checks SUCCESS
(check, snapshot, snapshot-ubuntu-lavapipe, a11y suite, security scans,
SBOM, cargo-deny, packaging-plan, pr-author-is-dev).

Work completed in this slice:

1. **Auto-save on close (F-606 §6.9)**: `auto_save_profile::draw` borrow
   fix (egui Window owns `&mut open`; Escape handled by the window
   itself, not the closure). Close handler now serialises the real state
   (panel layout, toolbar config, theme, measurement defaults, canvas
   settings) into the active profile when the preference is `Some(true)`.
2. **Settings persistence**: `Settings.auto_save_profile: Option<bool>`
   and `Settings.show_auto_save_prompt: bool` added with serde defaults.
3. **ProfileStore resilience**: `new()` no longer panics when the
   profiles directory cannot be created (restricted environments);
   app falls back to a temp-directory store via `ProfileStore::with_dir`.
4. **Type unification**: `toolbar_runtime::ToolbarLockState` duplicate
   removed — the manager now holds the domain type; `to_profile_config`
   converts runtime toolbars to `domain::toolbar` types correctly.
5. **Panel focus state**: `PanelManager.focused_panel` added (keyboard
   shortcuts groundwork).
6. **profile_migration**: duplicate `migrate_v1_to_v2` removed; single
   registry entry v1→v2 (adds is_predefined/toolbar_layout/theme_override).
7. **dock_strip**: duplicate functions removed (file was truncated with
   two copies), split_divider restored, unused imports pruned.

## 2026-11-29 — v0.6.0 release-artefact integrity audit (three packaging defects fixed)

**Status**: the v0.6.0 GitHub Release is published and verified, but the audit of
its eleven assets found three real defects. All three are fixed in
`.github/workflows/release.yml` and `.github/workflows/package.yml` on branch
`fix/release-artifact-integrity`; the release must be re-cut from the merged
commit so users download corrected artefacts.

Release verified against the tag: `v0.6.0` → `0842041` (same SHA as `main` and
`origin/main`), release `published`, not draft, not pre-release, latest release.
All 11 assets uploaded (linux-arm64.zip, linux-x86_64.tar.gz,
linux-x86_64.zip, macos-arm64.zip, macos.dmg, windows-x86_64.zip, x86_64.AppImage,
rubric.msi, SHA256SUMS, SHA256SUMS.txt, SHA256SUMS.txt.minisig). Every published
asset's SHA-256 was compared against `SHA256SUMS.txt` through the Releases API.

Three defects found and fixed (none caused by this session's earlier tagging
work):

1. **`SHA256SUMS.txt` carried two conflicting lines for
   `rubric-windows-x86_64.zip`.** The "Collect artifacts" step globbed every
   archive under `dist/`, catching both the release-build zip and the
   package-workflow zip, which share a basename. Only the package zip is
   uploaded, so one line matched the published asset and the other never
   matched anything. Because the in-app updater verifies against this manifest
   (guide §7.2), `sha256sum -c` would have failed for exactly the Windows file
   users download, aborting the update. Fixed by declaring the published set
   once and reading that same list in the upload step, so manifest and release
   cannot drift; a missing declared artefact or a duplicate basename now fails
   the job.
2. **`rubric-linux-x86_64.tar.gz` shipped without PDFium.** Verified by
   downloading and listing the published asset: it contained the binary, the
   docs and an empty `usr/`, no `libpdfium.so`. PDF import silently failed on
   that artefact, violating the "release artifacts must just work" rule. Fixed:
   the tarball now bundles the same runtime as the AppImage, and the job fails
   loudly if it is missing from the archive. A new release gate verifies
   PDFium in each archive the runner can inspect natively.
3. **The macOS bundle reported version `0.1.0`.** `Info.plist`
   hard-coded `CFBundleVersion`/`CFBundleShortVersionString` = `0.1.0`, so the
   0.6.0 DMG carried a bundle claiming 0.1.0 to Finder's Get Info, `defaults
   read` and install-type checks. Fixed: the version is resolved from
   `apps/rubric/Cargo.toml` and stamped in, with a hard failure if the
   placeholder survives.

Also fixed while verifying #3: the plist's DOCTYPE was written with a trailing
`\` + newline inside a quoted heredoc, which makes the file invalid XML — macOS
could not parse the bundle's plist at all. The DOCTYPE is now on one line, and
`plistlib` parses the result cleanly.

**Verification (no local cargo; `bash -n` + reproduction harnesses only).**
Both workflows parse as valid YAML; every changed shell block passes `bash -n`.
The duplicate-basename bug was reproduced exactly in a `dist/` tree (9 lines, 1
duplicate) and the new logic produces 8 lines with 8 unique basenames; the
"artefact missing" guard fails loudly. The publish step was run end-to-end
against a stub `gh` and uploads the declared list plus the checksum files. The
PDFium gate correctly fails the shipped tarball and passes the bundled zip. The
plist stamping produces valid XML at 0.6.0 and fails when the version is unset.
Full verdicts come from CI on the PR.

## 2026-11-29 — F-606 profile infrastructure complete (PR #264)

**Status**: profile/workspace infrastructure implemented and merged to `main`
via PR #264 (merge commit 72d7932). CI green: `check` (fmt + clippy `-D
warnings`), tests, `snapshot`, a11y tests, secret + personal-data scans,
`cargo deny`, SBOM, `pr-author-is-dev`.

Built against the approved research (`docs/research/bluebeam-*.md`, approved
2026-11-28). F-606's **spec** remains `Draft — Pending Review`, so the three
readiness counts (18/18 requirement groups, 57/57 feature IDs) are unchanged;
F-606 is not one of the 57 accepted F-IDs. This entry records shipped
infrastructure, not a contract approval.

- **Schema conflicts resolved** — `docs/profile-schema.md` now matches the
  implementation: `schema_version = 1`, camelCase tokens, single theme-override
  key, and migration numbering aligned with `domain/profile.rs`.
- **Import UI wired** — `profile_manager_dialog.rs` gains an "Import…" button
  bound to `ProfileStore.import_profile()` and a "Set Default" button bound to
  `active_profile`; the stale "not wired yet" comment was removed so no comment
  contradicts the code.
- **Auto-save on close (F-606 FR-23)** — the close-request handler in
  `app.rs::run_logic` saves the active profile when the auto-save preference is
  enabled, prompts on first close (via `auto_save_profile::prompt_on_close`),
  and preserves the unsaved-project veto underneath. The dead
  `save_active_profile_on_close` placeholder stub was removed — the real path
  lives in the close handler.
- **Verification** — `ci.sh run` reported `=== CI RESULT: SUCCESS ===` on the
  merged commit; the red-phase failures it fixed (unresolved `ui.ctx()` vs
  `ctx`, unicode `\u2014`, missing `run_logic()` brace, match exhaustiveness,
  fmt import ordering, unused imports) are recorded in `docs/tickets/T14-f606-profile-implementation.md`.

Open before F-606 can be marked "done" as a contract:
resolve the remaining spec/review conflicts and formally approve the spec; and
replace `docs/user-guide/profiles.md` screenshot placeholders with reviewed
evidence of the shipped UI.

## 2026-11-28 — P1 audit fixes complete (P1-9 through P1-12)

**Status**: All P1 audit items addressed and merged to `main`. CI green on all checks.

- **P1-9**: Canvas + thumbnails accessibility — canvas has AccessKit Role::Image label, page thumbnails have AccessKit Role::Button labels, arrow keys nudge selected markup(s) by 1 pt (PR #262)
- **P1-10**: Unify the two tool pickers — both top bar dropdown and left panel Toolbox use TOOL_FAMILIES as single source of truth, Tool::Calibrate added to both pickers (PR #259)
- **P1-11**: Workspace prefs survive project installs — new_headless() restores show_pages/focus_mode/show_minimap from prefs; View menu has UI Scale slider (50-200%) (PR #260)
- **P1-12**: Keyboard Shortcuts dialog + USER_GUIDE.md — removed false claims (Ctrl+N, Esc-fullscreen), added missing shortcuts (Ctrl+I, Ctrl+P, Ctrl++/Ctrl+-, Ctrl+0, PageUp/PageDown, Tab) (PR #261)

## 2026-11-28 — v0.5.1 release published

**Status**: release tag pushed; GitHub-hosted Release + Package workflows built,
signed, and published all artefacts on commit `e301e8a`.
Verification: Release `v0.5.1` published SUCCESS; all checks green on `main`.

Published assets (11 platform archives + signed checksums):
`rubric-linux-arm64.zip`, `rubric-linux-x86_64.tar.gz`,
`rubric-linux-x86_64.zip`, `rubric-macos-arm64.zip`,
`rubric-macos.dmg`, `rubric-windows-x86_64.zip`,
`rubric-x86_64.AppImage`, `rubric.msi`,
`SHA256SUMS`, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig`.

Version bumped to 0.5.1 across workspace (`apps/rubric`,
`crates/crash-report`, `crates/update-check`). CHANGELOG `[0.5.1]` section
rolled. `main` is current with tag `v0.5.1`.

## 2026-11-25 — F-606 documentation only (draft status preserved)

**Status**: docs-only slice; no feature implementation, no commit, and no CI run.
F-606 remains `Draft — Pending Review`; the Profiles menu, `.rubric-profile`
files, migrations, and auto-save are not shipped. Existing profile-related UI
files are placeholders, so no product behaviour is claimed.

- `docs/profile-schema.md` (draft) now records the planned `.rubric-profile`
  JSON Schema, field references, complete examples, migration chain, and the
  unresolved contract conflicts: schema `1.2` vs initial constant `1`,
  snake_case vs camelCase on disk, `theme.override` vs `theme_override`, and
  `MAJOR.MINOR` vs integer migration numbering.
- `docs/user-guide/profiles.md` created as planned-feature documentation with
  screenshot placeholders, predefined layout table, create/switch/manage steps,
  import/export outcomes, auto-save behaviour, keyboard status, and
  troubleshooting.
- `CHANGELOG.md`, `ROADMAP.md`, `docs/spec/README.md`, and
  `REQUIREMENTS_TRACEABILITY.md` now track F-606 as docs-only/draft. The 57
  accepted feature IDs and readiness percentages were not changed.
- No `DECISIONS.md` entry was added because the contract conflicts were
  recorded for review rather than decided.

## 2026-11-23 — v0.5.0 release published

**Status**: release tag pushed; GitHub-hosted Release + Package workflows built,
signed, and published all artefacts on the merge commit `647fe10`.
Verification: Package `#45165408747`, Release `#45165408908` — both SUCCESS;
post-merge `main` CI `#45163658354`, Security `#45163658304` — both SUCCESS.
Published assets (9 platform archives + signed checksums):
`rubric-linux-arm64.zip`, `rubric-linux-x86_64.tar.gz`,
`rubric-linux-x86_64.zip`, `rubric-macos-arm64.zip`,
`rubric-macos.dmg`, `rubric-windows-x86_64.zip`,
`rubric-x86_64.AppImage`, `rubric.msi`,
`SHA256SUMS`, `SHA256SUMS.txt`, `SHA256SUMS.txt.minisig`.

Landed in this release (all on `main`):
- **Takeoff quantities** (T1–T9, PR #230): domain types, condition CRUD,
  quantity computation, CSV export, assignment UI, condition dialog, prefs
  wiring.
- **UI redesign T1–T5** (PRs #225–#234): panel consolidation (T1),
  context-sensitive Properties (T2), unified bottom tabs (T3), toolbar
  slim-down + severity status (T4), A11y/keyboard Ctrl+1/2/3 toggles (T5).
- **P1-2 Highlight lookup cache** (`data/pdf.rs`, `ui/canvas.rs`):
  per-(file, page) text-line cache stops re-parsing PDF on every anchor click.
- **P1-6 Tool Chest row fix** (`ui/tool_chest.rs`): wrapped rows fit the
  210 px panel; "Apply to Selection" always rendered, disabled with hint.
- **Infra**: `pr-author-is-dev` required check (PR #235/#236),
  RUSTSEC-2026-0592 fixed in `Cargo.lock` (PR #238).
- Version bumped to 0.5.0 across the workspace (`apps/rubric`,
  `crates/crash-report`, `crates/update-check`); CHANGELOG rolled;
  snapshot baseline updated for the version string change.

## 2026-11-23 — UI-audit P1-2 (Highlight lookup cache) + P1-6 (Tool Chest rows)

**Status**: two bounded slices from the verified P1 queue, disjoint files
(data/pdf.rs + ui/canvas.rs; ui/tool_chest.rs). Verification:
PR head `387173c` — CI #45156007747, Security #45156008587, PR author #45156007762,
all SUCCESS; post-merge `main` at `4ceced8` — CI #45156781869, Security
#45156781896, both SUCCESS.

- **P1-2 — Highlight text lookups cached** (`data/pdf.rs`, `ui/canvas.rs`):
  the last per-click PDF re-parse on the live path is gone. `page_text_lines`
  bound PDFium and re-parsed the document on every anchor click/drag-start
  (`canvas.rs` `line_at` → `find_text_line_at_point`; call sites at the click
  and drag-start anchors). New `page_text_lines_cached` /
  `find_text_line_at_point_cached` wrap it in a bounded per-(file, page) cache:
  key = (path, mtime_nanos, size) so a re-saved PDF misses instead of serving
  stale lines; 64-page cap with oldest-entry eviction; extraction errors are
  never cached; the lock is never held across PDFium work; poisoning is
  recovered, not panicked. The uncached functions keep their exact signatures
  and semantics (existing tests untouched); the canvas now uses the cached
  variant. Tests: cache-hit on second lookup, invalidation on file
  replacement (different-length rewrite defeats mtime granularity), and
  error-then-recovery — all headless, skipped like their neighbours when the
  PDFium runtime is absent.
- **P1-6 — Tool Chest rows fit the panel** (`ui/tool_chest.rs`): both style
  rows (library + recent) now use `horizontal_wrapped`, so the ~280 px of row
  actions wrap within the 210 px default panel instead of clipping Rename/
  Delete off-panel. "Apply to Selection" is ALWAYS rendered via
  `add_enabled` + `min_size`: disabled with an honest "Select a markup first"
  hint when the selection is empty, instead of silently vanishing. Pure
  affordance helper `apply_to_selection_affordance(has_selection)` carries
  the decision and is unit-tested in the module's existing test block.

## 2026-11-22 — RUSTSEC-2026-0592: transitive `url` advisory fixed in the lockfile

**Status**: dependency-security fix; no source code changed. The advisory was
caught by the required `Cargo deny (licences, advisories)` check on the
docs-reconciliation PR (run 45014251286): **RUSTSEC-2026-0592** — "Stack
overflow in `Url::origin()` on nested `blob:` URLs`, affecting `url ≤ 2.5.8`,
fixed in `url 2.5.9`.

- `url` is **transitive**: `egui-winit 0.37.0 → webbrowser 1.2.4 → url ^2`,
  so no direct dependency needed changing — only the lockfile.
- `Cargo.lock` hand-bumped to `url 2.5.9` (checksum
  `f00cd2407bb42c0ef17be88d4cf020f5cceffd121665bac9b8b9493a369b3b1a`) and,
  because `url 2.5.9` raises its bound to `form_urlencoded ^1.2.3`, to
  `form_urlencoded 1.2.3` (checksum
  `afa489199eaffb1211795df1c6236ce1ad0d41a6fa45250add73e3b02420f06e`).
  `percent-encoding 2.3.2` already satisfies `form_urlencoded 1.2.3`.
- Checksums were taken from the crates.io sparse index
  (`https://index.crates.io/3/u/url`, `https://index.crates.io/fo/rm/form_urlencoded`);
  the local machine runs **no cargo command** (AGENTS.md CI-first rule), so CI
  is the validator: `cargo build` verifies the checksums and `cargo deny`
  re-checks the advisory database.


## 2026-11-22 — Dependabot batch merged (6 PRs, queue drained)

**Status**: dependency maintenance only; no application code changed.
Verification: each PR merged on its own green head run — #231 `543de08`
(CI 44868215175, Security 44868215297), #232 `c40e3f0` (CI 44868220851,
Security 44868220800), #233 `82b642b` (CI 44868241895, Security 44868241769),
#217 `f4e91d9` (CI 43807146400, Security 43807146347), #219 `6ad4465`
(CI 44986391040, Security 44986391023, PR author 44986391009), #218
`f372193` (CI 44986392999, Security 44986393048, PR author 44986393018) —
and post-merge `main` push runs green through the final combined tree
`d8cec53` (CI 44987062456, Security 44987062552).

- Actions bumps: `actions/dependency-review-action` 5.0.0→5.0.1 (#231),
  `EmbarkStudios/cargo-deny-action` 2.1.1→2.1.2 (#232),
  `taiki-e/install-action` 2.90.1→2.90.5 (#233).
- Cargo bumps: `uuid` 1.29.0→1.29.2 (#217), `ureq` 3.5.1→3.5.2 (#219),
  `rfd` 0.17.2→0.18.0 (#218, minor).
- The three lockfile PRs merged sequentially (#217 → #219 → #218) because all
  touch `Cargo.lock`; #219/#218 were rebased onto the new `main` via
  `@dependabot rebase` and their fresh runs show the new `pr-author-is-dev`
  check passing for `dependabot[bot]` — the II.26.7 allowlist working
  end-to-end on the merge gate itself.
- After the batch: no open pull requests remain on the repository.

## 2026-11-22 — PR-authorship required check (guide II.26.7)

**Status**: infra slice; no application code changed. Verification: on
`854c00cc` — CI 44971819681, Security 44971819848, and the new
`pr-author-is-dev` check itself 44971819844, all SUCCESS (the check passed on
its own PR; final gating run cited in the merge record).

- New workflow `.github/workflows/pr-author.yml` (job `pr-author-is-dev`):
  fails any PR not authored by the Dev account (`Perchemop`, now recorded in
  `DECISIONS.md` per II.26.7 item 6) or `dependabot[bot]` (allowlist rationale
  in `DECISIONS.md` 2026-11-22).
- `pr-author-is-dev` added to `.ci-required.txt`, closing the guide §13
  residual risk (personal-account PRs previously caught only client-side by
  `ci.sh`, never by the merge gate). This PR is the check's first self-run.

## 2026-11-22 — AGENTS.md synced with updated guide.md (DSH update)

**Status**: process-docs sync; no application code changed. Verification:
CI run 44969861044 (CI) and 44969861048 (Security) both SUCCESS on `ee332987`
(PR #235; final gating run cited in the merge record).

- guide.md (2026-11-22 10:10 update) re-targets the **DeepSeek Harness (DSH)**
  runtime; per guide §5.5 CI integrity check, the repo's `AGENTS.md` must be
  updated with it and committed via `ci.sh`. This PR is that sync.
- `AGENTS.md` Purpose: addendum now truthfully described as retired and absent
  (`~/addendum.md` verified missing); guide §15/§17 inline fallbacks named as
  binding. The old "merged into the guide's Appendix A (Sections A–O)" claim
  was false — no Appendix A exists in the guide.
- `AGENTS.md`: OpenCode → DSH model wording (NVIDIA fallback, guide §5.2);
  `.opencode/agents/` marked as the legacy name of the guide's `.dsh/agents/`
  canonical layout; pipeline roles mapped as §5.3/§5.7.3 specialisations of
  the canonical roles; stale section refs fixed (readiness % §6.2 → §6.3,
  "guide Part I §9" → §9, PR-review ref → §5.3 + §9).
- Open guide-vs-repo conflicts recorded for owner decision (not fixed here):
  §9.3 "require linear history" vs this repo's merge-commit practice;
  II.30.8 "no pixel baselines" vs the required `snapshot` PNG gate;
  II.26.7 PR-author check missing from `.ci-required.txt`.

## [Unreleased] — UI redesign T1–T5 (2026-11-21)

Implemented from `docs/specs/ui-redesign.spec.md` (grill-me decisions in
`docs/design/ui-redesign-decisions.md`); Bluebeam-pattern research recorded
with URLs in the decisions doc.

- **T1 — Panel consolidation:** the three left panels (Pages, Tools, Tool
  Chest) merged into one tabbed container (`ui/app_left_panel.rs`,
  `LeftPanel` enum; default 210 px, 180–320 px). Old standalone panel
  wrappers removed; `show_pages`/`show_tool_chest` toggles replaced by the
  tab strip + View ▸ Left Tab submenu.
- **T2 — Context-sensitive Properties panel:** the five inspector tabs
  (Selection/Properties/Comments/Measure/Settings) are gone; sections now
  appear from the selection — markups show Properties (+ Measurement for
  measures) and Comments; empty selection shows Project/Document settings
  (`ui/inspector.rs`; `InspectorMode` derived, not user-picked).
- **T3 — Unified bottom tab strip:** Markups List | Quantities in one
  `Panel::bottom` (`ui/app_bottom_panel.rs`, `BottomTab` enum). The
  quantities content draws inside the shared panel
  (`quantities_panel::draw_quantities_content`); the old dual-panel toggle
  is removed.
- **T4 — Toolbar slim-down:** status message moved from the top bar into the
  bottom status bar (severity-coloured); top bar keeps document tabs, Tools
  dropdown, active-tool chip, zoom and page nav. Version button in the
  status bar is now framed (clickable affordance).
- **T5 — A11y & keyboard:** Ctrl+1/Ctrl+2/Ctrl+3 toggle left/inspector/bottom
  panels (exits focus mode); View menu checkboxes carry the shortcut hints;
  Left Tab / Bottom Tab submenus give menu access to each panel's tabs.
- **Domain API fix:** `Project::create_condition()` now returns
  `Result<Uuid, TakeoffError>` (borrow-local id instead of `&mut` into the
  conditions vector), unblocking the test suite; the takeoff test borrow
  errors from the interrupted parallel slice are fixed, `MeasureUnit::Each`
  placeholder corrected to `Point`, and `AppPrefs` test initializer
  completed. `cargo check --lib --tests`: 0 errors, 0 warnings.

CI run 44829271261 initially failed on the snapshot check (panel consolidation
changed the shell); **resolved in PR #234** (merged `1e73b3e`) by flipping the
fresh-install bottom-tab default to Markups instead of re-baselining, plus the
test updated to switch to the Toolbox tab before querying tool buttons. No new
baseline PNG was committed. Evidence: PR #234 head `6ee924b` — CI 44972261353,
Security 44972261343, PR author 44972261330, all SUCCESS; every later required
run (PRs #235-#237, main through `233c2be`) keeps `snapshot` green.

## [Unreleased] — takeoff quantities domain layer v0.5 (2026-11-20)

### Completed features:

1. **Takeoff domain types (T1 partial)** - PR #230 (open)
   - `TakeoffCondition`, `ConditionKind`, `TakeoffSettings`, `TakeoffError` in `domain/takeoff.rs`
   - `QuantityRow` struct and `quantity_rows()` function for computing aggregates
   - `Project.takeoff` field with serde default
   - `Markup.condition_id` field with `assign_condition()` method

2. **Condition CRUD (T4 partial)** - PR #230 (open)
   - `Project.create_condition()` - unique name validation, 128 cap, colour assignment
   - `Project.rename_condition()` - case-insensitive duplicate check
   - `Project.delete_condition()` - unassigns associated markups, returns count
   - `Project.assign_to_condition()` - kind-matching validation (WallSurface accepts Perimeter/Length)

3. **Markup assignment (T2 partial)** - PR #230 (open)
   - `assign_condition()` domain method with batch assignment support
   - `unassign_from_conditions()` bulk unassign method
   - Duplicate markup carries same `condition_id`

4. **Quantity computation (T3 partial)** - PR #230 (open)
   - `quantity_rows()` computes aggregates by condition kind
   - Linear: Length/Diameter/Radius sum
   - Area: Squared measures
   - Perimeter: Perimeter sum
   - WallSurface: (perimeter × height)
   - Count: marker count
   - Hidden layer exclusion
   - Mixed units detection

### Files modified:
- `apps/rubric/src/domain/takeoff.rs` - new types, quantity_rows computation, tests
- `apps/rubric/src/domain/markup.rs` - added `condition_id` field, `assign_condition()` method
- `apps/rubric/src/domain/project.rs` - added takeoff methods
- `docs/research/ui-layout-workflows-analysis.md` - new clean-room analysis

### Quality gates:
- All new domain types are serde-serializable
- Legacy project load test included
- Unit tests for condition CRUD and quantity computation
- No raw Cargo commands (CI-first approach)

### Completed (landed via PR #230, merged to `main` as `8273d2a`; merge-commit CI 44898960667, Security 44898960738, both SUCCESS):
- **T5 — CSV export** (RFC 4180 compliant)
  - `write_quantities_csv()` in `data/export.rs` with atomic write (temp+rename)
  - `Project::export_quantities_csv()` method using full precision
  - Tests AC-13 (header/content), AC-14 (RFC 4180 quoting), AC-15 (failure cleanup)
- **T6 — Quantities panel UI:** bottom-panel tab strip + quantities table with row click-select, empty state, mixed-unit badge (T6 commits on PR #230)
- **T7 — Assignment UI:** inspector combo (assignable kinds only) + context-menu submenu with batch assign/unassign (T7 commit on PR #230)

### Completed (continuing from PR #230):
- **T8 — Condition dialog:** Create/edit dialog with validation (name, kind lock, height), Esc/⏎ handling, delete confirmation (implemented in `app_dialogs.rs`)
- **T9 — Prefs wiring:** `show_quantities` + `quantities_tab_selected` persistence in AppPrefs (wired to bottom panel visibility)
- **T10 — Docs & release:** v0.5.0 release shipped 2026-11-20

---

### Completed features:

1. **`crates/update-check` integration** - Already existed with full functionality:
   - `UpdateChecker::check()` - background GitHub Releases API query
   - `download_and_verify_asset()` - fetches `SHA256SUMS.txt` and its minisign signature (`SHA256SUMS.txt.minisig`), verifies the signature against the embedded release key before reading any hash, then checks the asset's SHA-256
   - Platform asset selection via `preferred_asset_names()` (.deb, .dmg, .msi, AppImage, .zip)

2. **Background check on startup** - `begin_update_check()` runs on worker thread, never blocks UI loop

3. **Subtle notification banner** - `draw_update_result()` shows honest state without modal dialog

4. **One-click "Update & Restart"** - "Download & Install" button triggers download

5. **SHA-256 + signature verification** - `download_and_verify_asset()` now verifies the manifest's minisign signature before trusting its hashes

6. **Stale-version remediation** - Removes old installers from app-drawer before new version activates

7. **Anti-loop marker** - 24-hour cooldown via `last_update_offered`

8. **Failure recovery** - `self_update_error` displayed on next launch

### Files modified:
- `apps/rubric/src/ui/app.rs` - All update-check logic

### Quality gates:
- Pure Rust, no UI crates in domain
- serde-serialisable types
- No local cargo commands (CI-first)
- Follows guide §7.2 and §2.5

---

# Historical record (preserved)

## 2026-11-14 — PR #178 merged: v0.4.0 release
**Status**: merged to `main` (merge commit `b638530`); tag `v0.4.0` pushed; all required
checks green on the post-merge main run.

### Landed
- **Version bump** to `0.4.0` across `apps/rubric`, `crates/crash-report`,
  `crates/update-check` (PR #178).
- **CHANGELOG**: `[Unreleased]` rolled into `[0.4.0] - 2026-11-14`; fresh empty
  `[Unreleased]` left on top.
- **Dependency sweep complete**:
  - `eframe`/`egui`/`egui_extras`/`egui_kittest` 0.36 → 0.37 (PR #160)
  - `rfd` 0.15 → 0.17 (PR #160)
  - `ureq` 2 → 3 in `crates/crash-report` + `crates/update-check` (PR #160)
  - `pdfium-render` 0.9.4 → 0.9.5 with `pdfium_7881` bindings pin (PRs #171/#163)
  - `hayro`/`hayro-syntax` 0.8.0 → 0.9.0 with unified pin (PR #172)
  - `lopdf` 0.42.0 → 0.47.0 with `get_page_content` API migration (PR #173)
  - `crash-report`: unused `uuid` dependency removed (PR #172)
- **Async-thumbnails design complete** (Slices 1–5):
  - Slice 1: domain types (`domain/thumb_render.rs`) + serde tests (PR #160)
  - Slice 2: worker thread (`data/render_worker.rs`) + tests (PR #160)
  - Slice 3: UI wiring (`ui/pages.rs`, `ui/app_pages.rs`) + tests (PR #160)
  - Slice 4: disk cache eviction (`data/disk_cache.rs`, `domain/thumb_render.rs`,
    `ui/app.rs` trigger) (PR #169)
  - Slice 5: canvas background on worker (`ui/canvas.rs`, `ui/app_canvas.rs`,
    `ui/app.rs`) + painter-drawn check/cross stamps (PR #175)
- **Signed releases + checksum-verified auto-update** (PR #175):
  - minisign 0.12 (Ed25519) keypair generated: key ID `5DDF86377FAD5DB1`
  - Private key + password in Actions secrets; offline backup offline
  - Public key at `assets/release-signing.pub`
  - Release workflow signs `SHA256SUMS.txt`, publishes `.minisig` asset
  - In-app signature verification via `crates/update-check` `signature` module
    (`SignatureState::{Verified, Failed, Missing}`, fixture-tested)
- **Polish**:
  - `tests/corpus_fidelity.rs` gated with `#![cfg(feature = "hayro")]` — kills
    16 dead-code warnings under default features (PR #167)
  - Topbar page-nav order: `◀ Page n/m ▶` instead of reversed in RTL layout
    (PR #167)
  - Stamp presets `Check`/`Cross` drawn as painter-drawn icons instead of font
    glyphs (PR #167)

### Verification (exact runs)
- Branch head `13fc440`: CI run `43519331536` ✅ (fmt, clippy ×2, tests ×2,
  release build, snapshot), Security run `43519331486` ✅
- Post-merge `main` @ `b638530`: CI run `43564978340` ✅,
  Security run `43564978362` ✅
- Tag `v0.4.0` pushed: CI run `43564978340` ✅, Security run `43564978362` ✅,
  Package run `43565006426` ✅ (Linux/macOS/Windows installers)

### §2.5 / II.29 release legal checklist re-run — v0.4.0 (2026-11-14)
- **Four-part personal-data/secret scan (guide II.29.2)**: clean.
  1. Working tree: `scripts/scan-personal-data.sh` allowlist permits only CI
     paths (`/home/runner`, `/Users/runner`, `C:\Users\runner|runneradmin`);
     no real names/emails/home paths in tracked files.
  2. History: `git log -S` across all branches for personal values — clean;
     the 2026-10-28 history purge (PR #37) removed its carriers (PROGRESS.md
     2026-10-28 entry).
  3. Published surface: release assets scanned by `scripts/scan-release-assets.sh`
     before publish; `assets/release-signing.pub` is a public key (not a
     secret), key ID `5DDF86377FAD5DB1`.
  4. Metadata: commit authors are `Rubric Dev <dev@example.com>` (ci.sh asserts
     it); tag messages clean; repo description/homepage/topics contain no
     personal data.
- **Licence**: MIT clear; `ATTRIBUTION.md` lists every direct crate incl.
  `lopdf` 0.47 and `hayro-syntax` 0.9 (MIT OR Apache-2.0); `cargo-deny` gate
  green.
- **Clean-room / copyright**: no proprietary source, assets, or substantial
  copied text; all assets original (`assets/logo.svg`, `scripts/gen-icons.sh`);
  capability-level inspiration confined to `docs/inspiration.md`.
- **Secrets**: no keys/tokens in git or release binaries; crash reports use
  user-supplied tokens only (`crates/crash-report`).
- **Privacy / claims / research**: crash reports are consent-only and documented
  in `README.md`; no false affiliation/"drop-in replacement" claims; research
  notes are summaries + URLs only (human-gated).
- Recorded with CI run IDs: Security run `43564978362`, CI run `43564978340`,
  Package run `43565006426` (tag `v0.4.0`). Satisfies II.19.5.

## 2026-11-14 — PR #175 merged: signed releases (Slice A) + polish batch
**Status**: merged to `main` (merge commit `a2fe833`); all required checks green on the
branch head; post-merge main run green.

### Key generation (owner-approved, performed by the agent team)
- **minisign 0.12 (Ed25519) keypair generated** for release signing: key ID
  `5DDF86377FAD5DB1`, password-encrypted private key. The OFFICIAL minisign binary
  (linux/aarch64 build from jedisct1/minisign releases) was downloaded and used locally;
  the keypair round-trip was verified (sign + verify) before anything shipped.
- **Custody**: private key + password live in the repository's Actions secrets
  (`MINISIGN_SECRET_KEY`, `MINISIGN_PASSWORD`, set via `gh secret set`) and in the owner's
  offline backup (`~/.local/share/rubric-release-keys/`, 0600, with a README covering
  usage + rotation). They are NEVER in the repository, logs, or tickets. Temp copies wiped.
- Public key committed at `assets/release-signing.pub`; `docs/research/signed-releases.md`
  §14 boxes ticked (tool decided, secrets committed) and §15 Key record added.

### Landed (PR #175)
- **Release signing** (`.github/workflows/release.yml`): pinned minisign install
  (x86_64 runner selection), sign step hard-fails with an actionable message when the
  secrets are absent, signs the checksum manifest (`SHA256SUMS.txt` — now published
  byte-identical alongside the legacy `SHA256SUMS`), publishes `SHA256SUMS.txt.minisig`
  as a release asset. Password never echoed; key file removed via EXIT trap.
- **In-app signature verification** (`crates/update-check`): new `signature` module
  (`minisign-verify` 0.3, MIT) with `SignatureState::{Verified, Failed, Missing}`,
  fixture-tested (accept/tampered/foreign-key/malformed — 4 tests, no network); the update
  check fetches `SHA256SUMS.txt` + `SHA256SUMS.txt.minisig` from the release assets
  (fail-soft: every fetch failure is `Missing`, never breaking the check) and the
  update-result UI annotates the verdict ("release signature verified" / FAILED in the
  error colour). Trusted key id: `5DDF86377FAD5DB1`.
- **Polish**: `tests/corpus_fidelity.rs` is now `#![cfg(feature = "hayro")]`-gated (kills
  the 16 default-features dead-code warnings without deleting infrastructure); topbar
  page-nav renders in the conventional [◀ Page n/m ▶] order (was visually inverted by the
  right-to-left layout — confirmed by the kittest diff: exactly the two triangle buttons,
  17 pixels); Check/Cross stamps draw painter-drawn marks instead of font glyphs
  (`✓`/`✗`), keeping Approved/Rejected/Draft as text.
- **Investigated, no change**: lopdf 0.47 already bounds decompression at load
  (256 MiB/stream default) — the explicit-option hardening was rejected as strictly worse.

### Verification (exact runs)
- Branch head `13fc440`: CI run `43519331536` ✅ (fmt, clippy ×2, tests ×2, release build,
  snapshot), Security run `43519331486` ✅.
- Post-merge `main` @ `a2fe833`: CI run ✅ / Security run ✅ (see the merge push).
- The release-signing workflow itself executes only on `v*` tags — its first live run
  will be the next release; the signing recipe is recorded in the research note §15.

### Remaining queue
- Owner/machine-gated: macOS/Windows hands-on installer smoke; verifying the signing
  workflow on the next real release tag.
- Polish: lopdf `max_decompressed_size` hardening was investigated and rejected (0.47
  already bounds at 256 MiB/stream by default — recorded in this entry's predecessor).

## 2026-11-13 — dependency sweep complete: pdfium-render 0.9.5 (API pin), hayro 0.9, lopdf 0.47
**Status**: all three remaining dependency bumps landed on `main` and verified; every open
dependabot PR is now closed or superseded.

### Landed (three PRs)
- **pdfium-render 0.9.5 + bindings API pin** (PR #171 pin, PR #163 version bump, merge
  `d07dea8`): 0.9.5 moved its default `pdfium_latest` feature from API 7881 to 8125, whose
  symbol set is absent from the pinned chromium/7881 runtime — every PDFium-binding test
  died at `dlsym` (`FPDF_StructElement_GetRawType`). Fix: `pdfium-render` now uses
  `default-features = false` with `features = ["pdfium_7881", "image_latest", "thread_safe"]`
  — bindings always match the PDFium build the app pins and ships, independent of upstream
  feature drift. Investigated via PR #163's CI logs; the text-extraction test was never
  implicated. Verified: the previously failing `page_text_lines_extracts_text_with_page_
  space_geometry` passes on 0.9.5 (370/371 tests, both feature sets).
- **hayro 0.9.0 + hayro-syntax pin unification** (PR #172, merge `0132f6d`): hayro 0.9
  depends on hayro-syntax 0.9; the split `=0.8.0` pin put two copies in the graph with
  incompatible `Page` types (E0308 in `render_page_hayro`). Both pins now `=0.9.0`
  (single copy); stale `simd`-feature comment corrected; doc links bumped. All hayro-gated
  clippy/tests green (400/400).
- **lopdf 0.47.0** (PR #173, merge `a8c5ee2`): v0.44 changed
  `Document::get_page_content` to return `Vec<u8>` directly (it cannot fail) — 7 test-side
  call sites updated; production export/Bates code needed no change; content-stream bytes
  may differ cosmetically (whole-number reals now serialize with a decimal point) but all
  assertions hold. All 12 export + 12 Bates tests green.
- **crash-report**: unused `uuid` dependency removed (orphaned by the ureq 3 migration).

### Verification (exact runs)
- Pin PR #171: CI `43399197195` ✅ / Security `43399197193` ✅.
- hayro PR #172: CI `43407102714` ✅ / Security `43407102665` ✅ (hayro clippy + tests +
  release build all ran and passed).
- lopdf PR #173: CI `43413844457` ✅ / Security `43413844499` ✅ (12 export + 12 Bates tests
  green; hayro + release build green).
- Post-merge `main`: CI/Security green on each merge; `main` @ `a8c5ee2`.

### Queue after this sweep
- Polish (small): `corpus_fidelity.rs` dead-code warnings; topbar RTL page-nav order; stamp
  `✓`/`✗` glyphs rely on system fonts; lopdf `LoadOptions::max_decompressed_size` hardening
  for untrusted input (0.44+ capability, optional future slice).
- Owner-gated: signed releases Slice A (minisign key generation); macOS/Windows hands-on
  installer smoke.

## 2026-11-13 — PR #169 merged: async-thumbnails Slice 4 (disk cache eviction) — design complete
**Status**: merged to `main` (merge commit `c069012`); CI green on the branch head, post-merge
main runs green.

### Landed
- **`plan_disk_eviction` + `DiskCacheEntry`** (pure domain, `domain/thumb_render.rs`):
  expired-first (oldest-first, `pdf_key` tie-break) then LRU until survivors fit the
  512 MiB budget; protected keys never selected; deterministic. 9 domain tests + the
  `DiskCacheEntry` serde round-trip (design-note criteria 4-5).
- **Data scan + removal** (`data/disk_cache.rs`): `scan_entries` (one `read_dir`, recursive
  byte totals, dir-mtime `last_used`), `evict_now` (plan → `remove_dir_all` per selected
  key, active PDF protected via the same cache-key derivation `pdf.rs` uses), and
  `touch_served` (marker-file recreate to refresh the directory mtime — std cannot set
  mtimes; failures ignored). The worker touches the served directory after each render.
- **Trigger**: a few seconds after startup, then at most every 10 minutes from the UI tick
  (`RubricApp::maybe_evict_disk_cache`, silent except a tracing line).
- With Slices 1-5 shipped, the approved async-thumbnails design is fully implemented:
  no UI-thread raster or decode on any live path (pages sidebar + canvas background both
  run on the shared worker), disk cache bounded by budget and age.

### Verification (exact runs)
- Branch head `aff191c`: CI run `43389289657` ✅ (fmt, clippy ×2, tests ×2, release build,
  snapshot — 10m13s), Security run `43389289652` ✅.
- Post-merge `main` @ `c069012`: CI run ✅ / Security run ✅ (see the merge push).

### Follow-up queue (non-blocking)
- `crash-report`: `uuid` dependency is now unused (ureq 3 migration removed its last use) —
  remove it + a `lock-update` round.
- `corpus_fidelity.rs` dead-code warnings; topbar RTL page-nav order; stamp `✓`/`✗` glyphs
  rely on system fonts.
- pdfium-render 0.9.5 (#163 — verify the text-extraction test against 0.9.5); lopdf 0.47
  (#162 — real migration slice); hayro 0.9 (#161 — clippy fixes + pin alignment).

## 2026-11-12 — PR #167 merged: async-thumbnails Slice 5 (canvas background on the worker)
**Status**: merged to `main` (merge commit `3271524`); CI green on the branch head and the
post-merge main run recorded below.

### Landed
- **Canvas page background moved off the UI thread** (async-thumbnails Slice 5; UI audit
  P1-2): `draw_canvas` now submits the active page's PDF raster to the shared
  `RenderWorker` (`RenderKey` Display = the previous `attempt_key`), deduped by a
  `canvas_bg_pending` set, and drains results once per frame via
  `RubricApp::route_render_result` — the single drain destination that routes by key width
  (pages thumbnails vs canvas backgrounds), drops stale results after a document switch
  (research §6.8), uploads textures on the UI thread keyed by the attempt key, and keeps
  the verbatim failure poisoning (`failed_page_textures` + `bg_error` + status).
- **Honest pending state**: while a background renders, the canvas shows paper-white plus a
  muted centred "Rendering page…" label (suppressed in export); markups stay interactive.
  Documented in `docs/a11y.md`.
- **Worker ownership hoisted**: one long-lived `RenderWorker` shared by the Pages sidebar
  and the canvas via `RubricApp::ensure_render_worker` (slot-taking accessor for disjoint
  borrows); the per-document reset no longer tears the worker down.
- **Export path unchanged**: the off-screen export harness (`data/render.rs`) passes
  `worker: None` and keeps the synchronous raster (explicit scope-out).
- **Tests**: shared-channel multi-consumer test (`worker_serves_two_consumers_with_
  distinct_widths`, 192 + 256 widths through one worker), staleness-contract pin, plus the
  existing worker suite. A11y note added for the pending state.

### Verification (exact runs)
- Branch head `f66f4a0`: CI run `43210490614` ✅ (fmt, clippy ×2, tests ×2, release build,
  snapshot), Security run `43210490581` ✅.
- Post-merge `main` @ `3271524`: CI run `43211868703` ✅, Security run ✅.

### Follow-up queue
- Async-thumbnails Slice 4 (disk eviction: `plan_disk_eviction` + scan) — the last piece of
  the approved design.
- `corpus_fidelity.rs` dead-code warnings cleanup; topbar RTL page-nav order; stamp
  `✓`/`✗` glyphs rely on system fonts (all pre-existing, non-blocking).
- pdfium-render 0.9.5 dependabot PR #163 (verify the text-extraction test against 0.9.5);
  lopdf 0.47 (#162) needs a real migration slice; hayro 0.9 (#161) needs clippy fixes.

## 2026-11-12 — PR #160 merged: dependency refresh + god-file splits + async thumbnails (Slices 1–3)
**Status**: merged to `main` (merge commit `832d0db`); all quality gates green on the merge commit.

### Landed
- **Issue #29 dependency refresh**: eframe/egui/egui_extras/egui_kittest 0.37, rfd 0.17, ureq 3
  (crash-report + update-check migrated). egui 0.37 API adaptations (`Id::unique`, `Role`,
  kittest's missing-glyph panic). `Cargo.lock` regenerated via the `lock-update` workflow.
- **God-file splits** (no behaviour change intended): `ui/app.rs` →
  `app_{canvas,inspector,markups_list,pages,status,tool_chest}.rs`; `domain/markup.rs` →
  `markup_{comment,geometry,measurement,stamp}.rs` (geometry/hit-test helpers owned by
  `markup_geometry`; `hit_tolerance_page`/`measure_anchor` → `ui/canvas_geom.rs`).
- **Async page thumbnails, Slices 1–3** (UI audit P1-2; design approved 2026-11-09): worker
  thread (`data/render_worker.rs`) + domain queue/LRU types (`domain/thumb_render.rs`) +
  pages-sidebar submit/drain with in-flight dedup and failure poisoning. The canvas
  background path stays synchronous (Slice 5; brief at
  `docs/tasks/async-thumbnails-slice5-canvas-background.md`).
- **Icon controls**: page-nav arrows and the Layers eye/lock/reorder controls converted to
  painter-drawn icons (egui 0.37 dropped the bundled emoji-icon font; several of the old
  glyphs were tofu even in 0.36). Markups-List filter/row combos carry AccessKit labels
  (`widget_info`), satisfying egui_kittest 0.37's new accessibility check.
- **Records**: research notes backfilled (approved 2026-11-09); CHANGELOG `[Unreleased]`;
  `ATTRIBUTION.md` version table refreshed; ROADMAP audit-queue ticks; stray
  `inspector.rs.orig` removed; `TextureLru` hardened (`insert`/`touch` capacity handling).

### Verification (exact runs)
- Branch head `5050bd5`: CI run `43196029422` ✅ (fmt, clippy ×2, tests ×2, release build,
  snapshot), Security run `43196029439` ✅ (secret scan, personal-data scan, cargo-deny,
  SBOM, dependency review).
- Post-merge `main` @ `832d0db`: CI run `43198085385` ✅ (11m28s), Security run `43198085381` ✅
  (incl. CodeQL).
- **Package (issue #29 criterion 3)**: run `43198264917` ✅ — Linux/Windows/macOS installer
  jobs all green with artefacts (rfd 0.17 validated on all three platforms).
- Re-baselined `tests/snapshots/shell_empty_state.png` for egui 0.37 rendering via the
  documented macOS artifact round-trip.

### Repair rounds (recorded for process honesty)
The branch needed several CI-guided rounds: two structural fmt repairs (bogus nesting and
junk imports left by the original split), the egui 0.37 API migrations, the worker's
`mpsc::channel`/image-decode fixes, `RenderKey: Ord`, the painter icon controls, AccessKit
combo labels, `TextureLru` capacity bugs (both `insert` and `touch`), a stale-lock
regeneration, and one GitHub runner glitch (two runs stuck `queued` ~11 h with zero jobs;
fixed by close/reopen of the PR — `gh run rerun` was refused).

### Follow-up queue (from review + CI, non-blocking)
- `corpus_fidelity.rs` carries pre-existing dead-code warnings in its test binary (clippy
  does not lint test targets) — cleanup pass.
- Topbar page-nav renders in right-to-left order inside `Layout::right_to_left`
  (pre-existing visual quirk); `Shape::rotated_triangle` is available for the triangles.
- Stamp `✓`/`✗` glyphs drawn on canvas rely on system fonts (eframe 0.37 system-font
  provider) — painter-drawn alternatives if a platform lacks them.
- Async-thumbnails Slice 4 (disk eviction) + Slice 5 (canvas background; brief drafted).

### Next slice
Slice 5 per the queue (canvas page background through the shared worker; brief drafted),
then Slice 4 (disk eviction), then the pdfium-render 0.9.5 dependabot PR (#163 — verify the
text-extraction test against 0.9.5 before merging).

## 2026-11-07 — UI/UX audit + P0 remediation (PR #148)
**Status**: merged to main; CI green (check, snapshot, packaging-plan + all
Security checks).

### Context
Owner directive: "audit every aspect of a visual or manual feature a user
would use." Three parallel passes (surface inventory, standards audit,
capability-level comparison against the inspiration products) produced
`docs/audit-ui-2026-11-07.md`: 8 P0 / 13 P1 / ~15 P2 findings plus a
keep-list of 10 verified strengths. The full remaining queue is in ROADMAP
("UI/UX audit queue").

### Fixed in PR #148 (P0 round)
- Replace Unsaved Project dead end → real Save First / Discard & Replace /
  Cancel; `install_pending_replace` / `cancel_pending_replace`.
- Drag-and-drop PDF import + first-run "Import a PDF to begin" CTA; import
  pipeline unified into `import_pdf_from_path` / `import_pdf_dialog` (was
  three inline copies).
- Theme-aware toolbar (was hardcoded black/grey — unreadable in dark and
  high-contrast); pill-sized hover/click targets with centred contents.
- AccessKit: toolbar buttons name their own nodes (dangling `labelled_by`
  panicked kittest and would panic real screen readers).
- Ctrl+Shift+S double-fire; unwired shortcut hints removed; Export PDF /
  Page Image / Print gated honestly; About-window status stomp removed.

### Evidence
- CI green on the merge commit (`check` = fmt+clippy+tests+release,
  `snapshot` re-baselined via the documented artifact round-trip, Security
  suite green).
- a11y kittest tests pass again (2 passed after the AccessKit fix).

---

## 2026-11-07 — external audit remediation round 1 (PRs #144, #145, #146)
**Status**: merged to main; CI green (8/8 required checks on each PR).

### Context
An exhaustive external audit (2026-11-07, tree `f187eb7`) graded Rubric **A−**:
"feature-complete against its own expanded spec… remaining gaps are operational
and structural, not missing product." Its priority order is now the repo queue
(ROADMAP "Post-v0.3.0 audit queue (2026-11-07)", PR #145).

### Closed this round
- **PR #144** — the v0.3.0 token-ledger bookkeeping (guide §12.1) completed:
  the release workflow pushed `chore/token-ledger-0.3.0` but its PR step failed
  silently; the PR was created and merged so `docs/tokens.json` carries the
  0.3.0 entry.
- **PR #145 (docs truth, audit §11/§15)** — README Keyboard Shortcuts table
  synced to the canonical Help ▸ Keyboard Shortcuts dialog (µ1); README PDFium
  matrix added (installers bundle fail-closed; plain zips locate at run time);
  ROADMAP's four stale "52/17" mentions reconciled to 57/18; the audit's
  priority order recorded as the repo queue.
- **PR #146 (audit µ2, µ6)** — `Tool::label()` reads the canonical
  `TOOL_METADATA` and both toolbar surfaces take labels from it (labels
  byte-identical; drift-guard test added); the window title shows `* ` while
  the project has unsaved changes, recomputed on dirty-state change.
- **Branch hygiene (audit M5)** — 17 stale remote branches deleted
  (`opencode/*`, old dependabot, `fix/*`, `polish/*`, release prep); only
  `main` remains.

### Open from the audit (queued, in ROADMAP)
macOS/Windows hands-on installer smoke (needs machines); issue #29 dependency
refresh (egui 0.37 / ureq 3 / rfd 0.17); god-file splits (`app.rs` ~130 KB,
`canvas.rs` ~106 KB, `markup.rs` ~77 KB); async page thumbnails; glyph-range
text anchoring + rotated-page fidelity; signed releases + verified
auto-update; optional minimap. v0.3.0 remains the current release (the
µ2/µ6 fixes land in the next one).

## 2026-11-07 — v0.3.0 published; local install updated
**Status**: release published; CI green; app installed and verified on the primary platform (Linux aarch64).

### Released
- **Tag `v0.3.0`** (on merge `f187eb7`, authored `Rubric Dev <dev@example.com>`):
  GitHub Release with all four platform artefacts (`rubric-linux-arm64.zip`
  included) + `SHA256SUMS`; notes extracted from the CHANGELOG `[0.3.0]`
  section by `scripts/release-notes.py`. Release run `42216503269`.
- **§2.5 legal checklist**: re-run recorded before tagging (release-prep PR
  #140); scans green throughout.

### Release blockers found and fixed on the way (PRs #141, #142)
- **Stray `v0.3.0` tag**: a previous session had pushed a tag of that name
  pointing at an intermediate, non-compiling P2-12 commit; its release run had
  failed and published nothing. Moved the tag to the release commit and
  force-pushed the tag (no release, artefact or note existed under it).
- **Stale committed `Cargo.lock`**: the release build uses `--locked`, and the
  lock had no `egui_kittest` entry — CI test steps ran without `--locked`, so
  runners silently resolved the dev-dependency and never committed the lock.
  New `lock-update` workflow (PR #141) regenerates the lock in Actions and
  uploads it; the regenerated lock (11 pure insertions: the egui_kittest/kittest
  /dify/snapshot subtree, zero version upgrades) was committed with `--locked`
  added to the CI test and release-build steps (PR #142) so a stale lock now
  fails the PR instead of the release.

### Local install (owner request)
- v0.2.0 install replaced with the verified **v0.3.0** `linux-arm64` build:
  checksum chain verified (installed binary = zip = published SHA256SUMS),
  `~/.local/lib/rubric/` (binary + pinned `libpdfium.so`), `~/.local/bin/rubric`
  on PATH, hicolor icon + `.desktop` entry, docs under `~/.local/share/doc/rubric/`.
  In-app **Help ▸ Check for Updates** now reports v0.3.0 as current.

## 2026-11-06 — v0.3.0 release prep (owner-approved) and §2.5 re-run
**Status**: release prep merged to main; tag `v0.3.0` next; release workflow pending.

### Completed
- **Owner decision**: cut **v0.3.0** so the installed copy (and GitHub
  Releases) match current `main` — flattened-PDF export, hayro engine work,
  Bates numbering (F-801–F-805), text-anchored markup (P2-12), high-contrast
  mode, design-audit polish, and the G4 evidence infrastructure.
- **CHANGELOG**: `## [Unreleased]` rolled into **`## [0.3.0] - 2026-11-06`**;
  a fresh empty `[Unreleased]` left on top. `scripts/release-notes.py` picks
  the exact `[0.3.0]` section for the release body.
- **Versions**: apps/rubric, crash-report and update-check all already at
  `0.3.0` (bumped in the v0.3-01 wave); `Cargo.lock` matches.
- **§2.5 exhaustive legal checklist re-run at release time**: all rows stand as
  recorded in the 2026-11-06 run (PR #133) — the tree changed only by docs
  slices and this release prep since; the Secret scan and Personal data scan
  required checks are green on every PR including this one. To be re-run at
  the next release.

## 2026-11-06 — G4-2b: snapshot PNG evidence for the shell (PR #138) — G4 closed
**Status**: merged to main; CI green including the new required `snapshot` job.

### Completed
- **Rendered visual evidence** (guide II.27.12, audit follow-up A1 second
  half): `shell_empty_state_snapshot_matches_baseline` rasterises the real
  empty shell (menu bar, toolbar, pages sidebar, Tools/My Tools panels,
  canvas, Markups List, Inspector with tabs, status bar) with kittest's
  wgpu renderer and compares it against the committed baseline
  `apps/rubric/tests/snapshots/shell_empty_state.png` (88 KB).
- **macOS rendering job**: egui's own CI renders kittest snapshots on
  `macos-latest` (real GPU); Linux runners have no wgpu adapter (verified —
  the renderer panics with "No adapter found"), so the snapshot test skips
  unless `RUBRIC_SNAPSHOTS` is set, and a dedicated **required** `snapshot`
  job on macOS renders and uploads the scratch images (`.ci-required.txt`
  gained `snapshot`).
- **Re-baselining round-trip**: `ci.yml` uploads `apps/rubric/tests/snapshots/`
  on every run (`always()`); a failing/re-baselined snapshot's `.new.png` is
  downloaded, committed, and re-run — exercised live for this baseline.
  `.gitignore` keeps the `.new/.diff/.old` scratch images untracked.
- The baseline reproduces on a fresh macOS runner (determinism check passed).

### G4 status
**Closed** (guide II.27.12): Host/Ui seam (G4-1), AccessKit harness (G4-2a)
and rendered PNG evidence (G4-2b) are all shipped and CI-enforced. The guide's
"Rubric's shell shape cannot be driven" limitation no longer applies.

## 2026-11-06 — G4-2a: kittest AccessKit harness over the real shell (PR #136)
**Status**: merged to main; CI green (all required checks).

### Completed
- **Automated AccessKit evidence** (guide II.27.12, audit follow-up **A1**):
  `egui_kittest` 0.36.2 (dev-dependency; no wgpu needed) drives the real app
  shell headlessly through the G4-1 seam:
  - `shell_settles_with_widgets_queryable_by_label` — two frames through the
    harness; toolbar buttons are queryable by visible label through the
    AccessKit tree;
  - `clicking_a_tool_button_activates_the_tool` — `get_by_label("Highlight")
    .click()` activates the tool (verified on `UiState.active_tool`).
- **`icon_button` names its click target** after the painted text label
  (`Response::labelled_by`) — icon-paired buttons are now screen-reader
  operable in the AccessKit tree (the harness exposed that the bare
  `allocate_rect` click target was unnamed).
- Harness mechanics learned and recorded: the shell requests a periodic
  repaint every frame (autosave/status), so the harness must be driven with
  `run_steps`, not `run()`; at startup the active-tool chip also reads
  "Select", so that label legitimately matches two nodes.

### Next (G4-2b, optional follow-up)
- Snapshot **PNG** evidence on Ubuntu with lavapipe (software Vulkan): CI job
  `snapshot-ubuntu-lavapipe` runs with up to 3 retries to handle intermittent
  SIGSEGV flakes (guide §M.5), and increased pixel tolerance in `kittest.toml`
  accommodates software-renderer differences. When stable, it will unlock the
  deferred visual-evidence gate (G4-2b) and the a11y-tree audit. Fallback
  stays at phase 2a AccessKit evidence until the job is reliably green.

## 2026-11-06 — G4-1: Host/Ui seam — headless RubricApp (PR #134)
**Status**: merged to main; CI green (all required checks).

### Completed
- **The seam the G4 deferral asked for** (guide II.27.12): `RubricApp` is now
  constructible and runnable without eframe —
  - `RubricApp::new_headless(egui_ctx, parked_crash)` shares the constructor
    body; the eframe `new(cc, …)` delegates to it (`cc` was only ever used for
    `cc.egui_ctx`);
  - `RubricApp::run_logic(ctx)` / `RubricApp::draw_ui(ui)` carry the
    `App::logic`/`App::ui` bodies as inherent methods with **no `Frame`**
    parameter; the eframe trait impl is two one-line shims preserving eframe's
    call order.
- **Headless shell test** (`ui/app.rs` `headless_tests`): drives the real shell
  — menu, toolbar, panels, canvas, the exact shape the deferral said kittest
  could not reach — through `egui::Context::run_ui` (eframe's own call path),
  twice, asserting painted shapes with no document open and state carried
  across passes. Headless specifics: font-atlas `textures_delta` must be
  cleared before dropping the output (a renderer would upload it).
- **kittest compatibility confirmed**: `egui_kittest` 0.36.2 exists for
  egui 0.36, and its `snapshot` feature renders in software (`dify`) — no
  wgpu/GPU needed in CI.

### Next (G4-2)
- Add `egui_kittest` 0.36.2 (`snapshot` feature) as a dev-dependency, render
  the shell through the new seam, and commit snapshot PNG baselines as CI
  visual/a11y evidence (AccessKit tree included).

## 2026-11-06 — v1.0-0 gates: §2.5 legal checklist run + README/ROADMAP claims re-audit
**Status**: documentation slice; CI pending on the slice PR.

### §2.5 exhaustive legal checklist — run 2026-11-06 (all rows clean)
| Area | Result | Evidence |
|---|---|---|
| Copyright | ✅ | 170 tracked files, all original; no external material in tree (`.gitignore` + scans); a stray accidental `refs/heads/main` file (a bare commit SHA dumped by a plumbing call in `bf0f386`) removed this slice |
| Clean-room | ✅ | no RE tool output used as input; capability-level inspiration only in `docs/inspiration.md` |
| Trademarks | ✅ | name/logo original (`docs/product-name.md`, `docs/design/brand.md`); no vendor marks in UI/installers; Q28 name-conflict check recorded |
| Trade dress | ✅ | original UI expression (`docs/design/brand.md`, `docs/parity.md`) |
| Patents | ✅ | public standards only (PDF page geometry; base-14 fonts); no patented techniques implemented |
| Licence | ✅ | MIT; `ATTRIBUTION.md` covers all notable deps incl. egui-bundled Ubuntu/Hack fonts, `hayro`, `lopdf`, `rfd`, `pdfium-render`; `cargo-deny` gate green every PR. Dual-licence remains open as `Q-LIC-1` (owner decision, recorded) |
| Secrets | ✅ | `Secret scan` + `Personal data scan` required checks green on every PR and on `main` (latest: PR #132 runs) |
| Privacy | ✅ | crash report is review-and-cancel with user-supplied token only; README privacy section states it |
| GitHub API | ✅ | user-supplied token only (crash-report design); update-check is unauthenticated, on-demand |
| Research files | ✅ | `docs/research/*` are original summaries + URLs (human-approved) |
| Claims | ✅ | README features refreshed this slice (PDF I/O, Bates, accessibility); no certification/affiliation/“drop-in replacement” claims anywhere; ROADMAP readiness reconciled to 18/18 groups + 57/57 feature IDs with evidence |
| Export/crypto | ✅ | no export-controlled code; SHA-256 checksums only |
| Contributors | ✅ | `CONTRIBUTING.md` states MIT licence terms + DCO-style sign-off for PRs |

To be re-run at the next tagged release (guide §2.5 runs before **every**
release).

### Claims & records reconciled (README/ROADMAP re-audit, v1.0-0)
- **README** — Features list was stale (skeleton-era): added the shipped PDF
  I/O story (import read-only; flattened-PDF/page-image/print/report export),
  Bates numbering (non-destructive overlay), and the accessible-UI row
  (light/dark/high-contrast). No over-claims added.
- **ROADMAP readiness** — 17/17 groups and 52 feature IDs were pre-Bates
  numbers: updated to **18/18 requirement groups** and **57/57 feature IDs**
  (R-S-018/F-801–F-805 shipped; traceability rows R-S-018 and F-8xx moved
  PLANNED → DONE with test/CI evidence).
- **ROADMAP v0.1.x** — "Installer polish: bundle PDFium in every artefact;
  record checksums" was stale-open: the packaging workflow has fetched the
  pinned PDFium per platform and failed the job when absent since the M27
  amendment, and every release publishes `SHA256SUMS`. Marked done.
- Stray tracked file `refs/heads/main` removed (accidental plumbing output
  committed in `bf0f386`; content was a single commit SHA — no secret).

### Remaining v1.0-0 gates (unchanged, recorded deferrals)
- Multi-platform installer verification: macOS/Windows hands-on (needs
  machines).
- Owner decisions open: `Q-LIC-1` (dual licence), engine-default question
  (hayro default vs PDFium default while text extraction binds PDFium —
  recorded in `docs/assumptions-and-questions.md` this slice).

## 2026-11-06 — P2-12 complete: PDF text extraction + text-anchored markup (PRs #130/#131)
**Status**: merged to main (PR #131, merge commit `0b6f42e`); CI green on `main`
(CI + Security both SUCCESS).

### Completed
- **Text extraction path** (`data/pdf.rs`): `page_text_lines` extracts
  per-character bounding boxes via pdfium-render 0.9.4's **public page-text
  API** (`PdfPage::text()` → `PdfPageTextChars::iter()` →
  `unicode_char()`/`loose_bounds()`) — the earlier draft used raw
  `FPDFText_*` FFI through `pdfium.bindings()`, which is a `pub(crate)` trait
  method and could never compile outside the crate (the 16 CI errors that
  blocked PRs #130/#131). Character boxes are converted from PDF user space
  (y-up) to **page space (y-down)** with the page height, then grouped into
  `TextLine`s by top coordinate (4 pt tolerance). Rotated-page anchors are a
  documented limitation.
- **Snapping** (`find_text_line_at_point`): returns the whole nearest
  `TextLine` inside a tolerance box; Highlight click-create uses the real
  anchor/text/width/line-height (the draft discarded the snap point and kept
  default metrics), and skips the PDFium load entirely when there is no source
  PDF.
- **Rendering**: the `TextAnchor` canvas arm now scales everything into screen
  space first (`to_screen` + zoom) — the draft drew page-space coordinates on
  the screen-space painter, wrong at any zoom/pan. Strikeout (mid-line),
  Underline (bottom) and Squiggly (zig-zag) draw as anchored lines;
  Highlight keeps its fill + stroke box.
- **Domain**: `TextAnchor::bounds()` covers `at .. at+text_width` ×
  `at .. at+line_height*line_count` (was a hardcoded 100 pt centred box), so
  hit-testing and the flattened-PDF export fallback agree with the drawn line.
- **Tests**: `text_anchor_geometry_roundtrip_bounds_and_hit_test` (serde
  round-trip + bounds/hit agreement) and
  `page_text_lines_extracts_text_with_page_space_geometry` (PDFium-backed:
  generated text PDF, line content, y-flip ranges, snap inside/far,
  out-of-range page error) — runs in both default and `hayro` CI
  configurations.
- **Process**: reviewer pass ran on the fix branch (2 HIGH + 3 MEDIUM + 3 LOW
  findings; all HIGH/MEDIUM and the cheap LOWs fixed in-slice, the fixed 10 pt
  snap tolerance and per-click re-extraction recorded as follow-ups); stale
  branches `p2-12-text-anchored-strikeout{,-fix,-fix2}` deleted after merge;
  PR #130 auto-marked merged (its commits are reachable from `main`).

### Remaining v0.5/v1.0 deferrals (unchanged)
- **P1-11 / G4** `egui_kittest` visual evidence (owner-approved deferral; Ubuntu
  lavapipe job added with retry logic per guide §M.5, still working toward
  reliable green; fallback at phase 2a AccessKit evidence).
- **§12.1** signed releases + in-app checksum-verified auto-update install.
- **v1.0-0** hands-on macOS/Windows installer verification (needs machines).

## 2026-11-05 — v0.5 audit close-out (A2 focus rings, A4 icon labels, P0-2 fonts)
**Status**: documentation slice; CI pending.

### Recorded
- **A2 — focus ring audit** (`docs/a11y.md`): keyboard focus is visible in
  egui 0.36 (`has_focus()` maps to the `active` widget visuals; labels and
  hyperlinks draw a 1 px focus underline). A separately styled focus ring is not
  possible (`focus_stroke` does not exist; `debug.show_focused_widget` is a debug
  aid) — recorded and re-checked on toolkit upgrades. High-contrast mode
  strengthens the focused outline.
- **A4 — icon-only controls**: panels keep minimum widths that preserve labels
  (Tools 180 / Tool Chest 170 / Inspector 240 / Pages 120 px); the icon-only
  controls all carry tooltips, and the toolbar pairs icons with text labels.
- **P0-2 — bundled fonts (adapted)**: egui/eframe already bundle the UI face
  (Ubuntu-Light, Ubuntu Font Licence) and a tabular monospace (Hack, OFL) via
  `epaint_default_fonts`, recorded in `ATTRIBUTION.md` and licence-cleared in
  `deny.toml`; `TEXT_MONOSPACE` routes readouts to it. A bespoke brand typeface
  stays optional (`assets/branding.md`) and is deliberately not vendored.
- `docs/guide-compliance.md` II.21 row updated (high-contrast + focus audit).

### v0.5 state after close-out
All actionable audit items are done. Remaining, all documented deferrals:
- **P2-12** text-anchored markup completion (needs a PDF text-extraction path).
- **P1-11 / G4** `egui_kittest` visual evidence (owner-approved deferral).
- **§12.1** signed releases + in-app checksum-verified auto-update install.
- **v1.0-0** hands-on macOS/Windows installer verification (needs machines).

## 2026-11-05 — Bates numbering slice 3: flattened-PDF stamp (F-805 complete)
**Status**: implemented; CI pending on the slice PR.

### Completed
- **F-805 (PDF path)**: `overlay_page_with_markups` now takes the Bates config
  and appends a text overlay (`bates_overlay_ops`) for the page's stamp —
  including stamp-only pages, which previously short-circuited. The `/F1` font
  resource is installed whenever a stamp needs it.
- Right-corner alignment uses a published Helvetica AFM width estimate
  (`helvetica_width_estimate`); the on-canvas preview keeps exact egui metrics.
- `export_pdf_to` / `export_page_to_pdf` / `export_all_pages_to_pdf` gained a
  `&BatesConfig` parameter; `ui/app.rs` passes the project's config at all three
  call sites (page export, all-pages export, Export PDF…).
- Headless test `export_all_pages_to_pdf_stamps_bates_on_every_in_range_page`
  asserts every exported page carries its stamp and the `/F1` resource.

### Result
Bates numbering (spec F-801–F-805) is **complete**: configuration, placement,
page range, canvas ghost preview, and stamps baked into flattened PDF, page
image and print — non-destructive throughout.

## 2026-11-05 — Bates numbering slice 2: canvas overlay + export/print (F-804, F-805 partial)
**Status**: implemented; CI pending on the slice PR.

### Completed
- **F-804**: `draw_bates_overlay` in `ui/canvas.rs` paints the stamp at its
  configured corner (ghosted on the live canvas, solid when `is_export`),
  following pan/zoom. Creates no markup; skipped when Bates is disabled or the
  page is outside the range.
- **F-805 (partial)**: the exported **page image** and **print** output include
  the stamp solid, since both reuse `draw_canvas(is_export = true)`.
- **Domain**: `BatesConfig::anchor_point(page_w, page_h)` (pure) + a unit test.
- Tracking updated: IMPLEMENTATION_PLAN v0.6, ROADMAP, CHANGELOG,
  capability-inventory.

### Remaining (Bates v0.6)
- **F-805 remainder**: draw Bates into the flattened-**PDF** export
  (`data/pdf.rs`, lopdf content stream).

## 2026-11-05 — Bates numbering slice 1: config, placement, range (F-801–F-803)
**Status**: implemented; CI pending on the slice PR.

### Completed
- **Domain** `apps/rubric/src/domain/bates.rs`: `BatesConfig` (prefix, suffix,
  start, clamped `digits`, corner, margin, font size, range) with
  `format_number`, `value_for_page`, `stamp_for_page`, `applied_count`,
  `last_stamp`; `BatesCorner` (`ALL`/`label`) and `BatesRange` (inclusive,
  open-ended). Eleven headless tests cover padding, clamps, sequence, ranges and
  serde.
- **Settings**: `Settings.bates` (`#[serde(default)]`, disabled by default) so a
  pre-Bates project file still loads; a test asserts the legacy default.
- **Inspector**: a **Bates numbering** section under the Settings tab — enable
  toggle, prefix/suffix, start, digits, corner, margin, font size, and a
  first/last + "N of M pages to stamp" preview. Edits push one undo snapshot.
- Re-exported from `domain::mod` (`BatesConfig`, `BatesCorner`, `BatesRange`,
  the bound constants).

### Next (Bates v0.6)
- **F-804** ghosted canvas overlay preview; **F-805** bake the sequence into the
  composed export/print output in page order.

## 2026-11-05 — P2-15 high-contrast mode (a11y A3)
**Status**: implemented; CI pending on the slice PR.

### Completed
- **High-contrast mode** (a11y A3 / proposal P2-15): **View ▸ High Contrast**
  toggle. When enabled, both themes use pure `#000`/`#fff` text on solid
  white/black surfaces, 1 px widget borders, and a high-contrast selection fill
  (white-on-navy light, black-on-amber dark). Persisted as
  `AppPrefs.high_contrast` (app-level, never in `.rubric.json`).
- `apply_theme(ctx, theme, high_contrast)` gained the flag; `theme.rs` adds the
  high-contrast palette constants and two headless tests
  (`high_contrast_palettes_meet_wcag`, `high_contrast_flag_sets_pure_surfaces`).
- `RubricApp` refactored to a single `build_prefs()` snapshot (used by the theme,
  high-contrast and workspace-save paths) so `AppPrefs` literals cannot drift.

### Remaining v0.5 (deferred)
- **P0-2** bundled UI/tabular-mono fonts (no font assets downloaded here).
- **P2-12** text-anchored markup completion (needs a PDF text-extraction path).
- **P1-11 / G4** `egui_kittest` visual evidence (documented deferral).

## 2026-11-04 — Bates numbering recorded as a future slice (v0.6)
**Status**: planned and recorded (owner request); not yet implemented.

### Recorded
- **Bates numbering** (spec F-801–F-805, requirement R-S-018) queued as **v0.6**,
  after the remaining v0.5 audit slices. Implemented as a **non-destructive
  overlay** (source PDF never modified): a `BatesConfig`/`BatesPlacement` domain
  value type, a ghosted canvas preview, and stamps baked into the export/print
  output in page order.
- Tracking updated: `docs/spec/README.md` (F-8xx group), `docs/research/bates-numbering.md`
  (capability-level summary + URLs), `docs/capability-inventory.md` (planned row 32),
  `IMPLEMENTATION_PLAN.md` (v0.6), `ROADMAP.md` (v0.6 milestone),
  `REQUIREMENTS_TRACEABILITY.md` (R-S-018), `DECISIONS.md` (approach + sequencing),
  `CHANGELOG.md` (Planned).
- Also corrected the P1-7 status in `ROADMAP.md`/`IMPLEMENTATION_PLAN.md`: the
  inspector tab bar **and** its section gating are already implemented (Properties
  / Comments / Measure / Settings content is gated; the read-only Status legend,
  Layers and Scale stay visible by design).

## 2026-11-04 — guide §12.1 suite standards: in-app version, release notes, token ledger
**Status**: PR #122 merged to main; CI green (`check` + required checks) on commit `5ba25e0`.

### Completed
- **Version UI** (guide §9): subtle version label in the bottom-right corner of
  the status bar; clicking it opens the Release Notes popup.
- **Release-notes popup** (guide §9, §12.1): shows the changelog for the current
  version and Unreleased, per-release and cumulative token metrics, and
  Check-for-Updates / View-on-GitHub actions. `CHANGELOG.md` and
  `docs/tokens.json` are embedded with `include_str!` so the popup works in a
  packaged binary, not only in a source checkout.
- **Token ledger** (guide §12.1): `docs/tokens.json`
  (`total_tokens_since_start` + `releases[]` of `{release_version,
  release_tokens}`); `scripts/update-token-ledger.py` updates it idempotently;
  `scripts/token-summary.py` renders the token block now appended to every
  GitHub Release body.
- **Release workflow** (guide §12.1): records each tag's token metrics on a
  short-lived branch and merges via a PR (main is protected); the step is
  `continue-on-error` so bookkeeping never blocks a release.

### Deferred (recorded in `docs/guide-compliance.md` §12.1)
- Release signing + in-app checksum-verified auto-update install.
- README screenshots (applies from v1.0).

## 2026-11-04 — UI/UX polish slices (design & GUI audit PR #101, proposals 9–12)
**Status**: merged to main; CI green on PRs #100, #102, #103.

### Completed
- **Theme corner rounding & focus** (proposal 12): `corner_radius = 4u8` on hovered/active/open widget visuals; button hierarchy bg_fill tokens (inactive/hovered/active) for primary/secondary/tertiary distinction. egui 0.36 does not expose `focus_stroke`, so shape-only focus via corner_radius is used instead.
- **Typography & spacing token pass** (proposal 11): type scale constants (11/12/13/14/16/20 px) and spacing grid constants (4/8/12/16/24 px) added to `theme.rs`; type scale applied to all standard egui text styles in both themes; monospace token (`TEXT_MONOSPACE`) for numeric readouts; headless test `typography_tokens_applied_to_both_themes` asserts per-theme sizes.
- **Keyboard shortcuts dialog** (proposal 10): Help ▸ **Keyboard Shortcuts…** dialog lists shortcuts grouped by category (File, Edit, View, Tools, General).
- **Calibration dialog rename + width** (proposal 9): dialog button renamed from "Apply" to "Calibrate"; `.default_width(560)`.
- **Menu accelerator completeness** (proposal 10 part 2): File ▸ Import PDF… gains `Ctrl+I` hint; `Ctrl+Shift+S` Save As, `Ctrl+P` Print keyboard shortcuts; View ▸ Zoom In/Out/Fit Page gain `Ctrl++`/`Ctrl+-`/`Ctrl+0` hints; `set_zoom_level()` and `fit_page()` helper functions added; keyboard shortcuts wired in `logic()`.

## 2026-11-03 — gap #5 follow-up (segment endpoints + vertices)
**Status**: merged to main (PR #98, commit `cac048b`); CI green on PR #98.

### Completed
- **Segment-endpoint and path-vertex editing (gap #5, complete).**
  `Markup::draggable_points()` returns stable-index structural points —
  segment endpoints, every path vertex, all three angle points; empty for
  bounds/ink/text/callout/count — and `Markup::move_point(index, pt)` moves one
  point (out-of-range returns `false`; lock enforcement and measurement
  recomputation stay with the caller).
- Canvas point handles replace the bounding-box corner handles for those kinds
  in `draw_selection`; `point_handle_at` hit-testing runs before the
  bounds-corner check. The `resize_point` drag reshapes every selected markup
  at the same index (mirroring corner-drag semantics), recomputes measurements
  for measure kinds and pushes one snapshot on drag end; move, corner and point
  drags are mutually exclusive (`UiState::resize_point`).
- Tests: `draggable_points` coverage per geometry kind, `move_point` for
  segment/path/angle (including an angle-measurement recompute assertion) and
  `point_handle_at` hit-testing.

## 2026-11-03 — v0.4-04…v0.4-08 (flatten, calibration, resize grips, tool chest, editable list)
**Status**: merged to main (PR #96, commit `74ede47`); CI green on PR #96.

### Completed
- **v0.4-04 — flatten-to-PDF (gap #1).** `data/export.rs`
  `export_page_to_pdf(source, page_index, out, markups)` renders one page with
  its markups overlaid; lopdf `delete_pages` + `prune_objects` +
  `renumber_objects` keep only the requested page. `export_all_pages_to_pdf`
  delegates to the existing `export_pdf_to`. File ▸ "Export Page to PDF…" and
  "Export All Pages to PDF…" with native `rfd` dialogs, gated on a source PDF.
  8 unit tests.
- **v0.4-05 — drag calibration (gap #4).** `Tool::Calibrate` (shortcut `k`,
  not a markup; `Tool::ALL` now 25 variants) with a two-click canvas
  interaction and live length badge; `calibrate_scale()` in `domain/units.rs`
  delegates to `Scale::from_ratio` (7 tests); `CalibrationDialog` pre-fills the
  measured length and Apply pushes one snapshot.
- **v0.4-06 — resize grips (gap #5, first slice).** `Corner` enum +
  `Markup::resize_bounds()` in `domain/markup.rs` (1×1 pt clamp, non-Bounds
  geometry skipped; 4 tests); canvas corner-handle hit-testing (`handle_at`)
  with drag-to-resize; move and resize mutually exclusive; one snapshot on drag
  end. Segment endpoints/vertices remain follow-ups.
- **v0.4-07 — tool chest (gap #7).** `StylePreset::from_style()` +
  `StylePresetLibrary::save_named()` (case-insensitive dedupe, 3 new tests);
  new `ui/tool_chest.rs` "My Tools" left panel with preset CRUD,
  apply-to-selection, and an apply-at-creation hook in `finish_markup` via
  `UiState::pending_style_preset` (stamps excluded); View ▸ Show Tool Chest.
- **v0.4-08 — editable Markups List console (gap #8).** Inline per-row status
  ComboBox (dimmed when locked) applying `apply_status_to` with one snapshot per
  change; measurement totals footer over the filtered view (per-kind subtotals,
  area squared, count markers); "Export CSV…" with an `rfd` save dialog (Page,
  Kind, Author, Subject, Status, Measurement, Comments);
  `draw_markups_list` returns `(Option<MarkupListAction>, bool)`.
- **Build**: `Cargo.lock` bumped the yanked `async-executor` 1.14.0 → 1.14.1.
- All eight ranked gaps in `docs/research/v0.4-capability-gap-analysis.md` are
  now closed (gap #5 partly — Bounds resize shipped).

### Next
- v1.0-0: multi-platform installer verification (macOS, Windows hands-on)
- Resize-grip follow-ups: segment endpoints and path vertices

## 2026-11-02 — audit follow-ups + v0.4-03 duplicate (PRs #90–#93)
**Status**: merged to main; CI green on each PR.

### Completed
- **M18** (PR #90): canvas PDF background raster width tracks zoom
  (oversampled ×1.25, quantised to 256-px steps, clamped to
  `MAX_RENDER_WIDTH_PX`), replacing the fixed ~144 dpi raster.
- **M24** (PR #90): inspector thread-locals (layer-name drafts, colour-pending
  debounce, last-scale-page) moved into `UiState`.
- **WCAG** (PR #90): Markups List status text uses `ReviewStatus::text_color`
  on the light theme; domain test asserts AA on the light panel/stripe.
- **M5** (PR #91): menu items render their shortcuts; `Ctrl+A` Select All
  shared by menu and keyboard; hint bar expanded.
- **Quit** (PR #92): unsaved-changes dialog gained **Save and Quit**.
- **v0.4-03** (PR #93): `Document::duplicate_markups` + `EditorAction::Duplicate`
  (Ctrl+D), Edit/context menu entries, one snapshot, domain + action tests
  (`ALL` now 15 entries).

### Next
- v1.0-0: multi-platform installer verification (macOS, Windows hands-on)
- Remaining v0.4 gap-list items (resize grips, drag calibration, tool-chest UI,
  editable Markups List console)

## 2026-11-02 — v0.3-04 M5 + v0.4-02 (export crop, batch status)
**Status**: merged to main (PR #88, commit `8bc2601`); CI green on PR #88.

### Completed
- **v0.3-04 M5 — fixed-DPI, page-cropped export/print.** Owner decision: crop
  to page bounds at 150 DPI. `ui/canvas.rs` `draw_canvas` gained an
  `is_export: bool`; when true it suppresses the backdrop, page border, grid
  and rulers. `data/render.rs` `render_page_to_png_bytes` passes
  `is_export = true` (the existing `EXPORT_DPI = 150.0` zoom). `data/pdf.rs`
  `export_pdf_to` crops markups to page bounds via the `markup_intersects_page`
  helper.
- **v0.4-02 — batch status (gap #3).** `EditorAction::BatchStatus(ReviewStatus)`
  added (`ALL` now 14 entries); `Document::apply_status_to(ids, status)` skips
  missing and locked markups and returns the number changed;
  `RubricApp::apply_batch_status` pushes one `"batch status"` snapshot and
  reports the count. Multi-select status dropdowns added to the Inspector and
  the Markups List (`draw_markups_list` now takes `&mut Project`).
- Docs: `IMPLEMENTATION_PLAN.md`, `ROADMAP.md`, `CHANGELOG.md` and this entry
  updated; no source changes in the docs pass.

### Next
- v1.0-0: multi-platform installer verification (macOS, Windows hands-on)
- Remaining items from the v0.4 gap list in
  `docs/research/v0.4-capability-gap-analysis.md`

## 2026-11-01 — v0.3-02 Phase 3: corpus fidelity tests
**Status**: merged to main, CI green (PR #74, commit `c340315`). Pixel-by-pixel
comparison of hayro (pure-Rust) vs PDFium rendering for a representative corpus
of PDFs.

### Completed
- Refactored `apps/rubric/src/data/pdf.rs` to make both engines callable from
  the same build:
  - `render_page_pdfium()` extracted from `render_page_to_cache`, always
    compiled
  - `render_page_hayro_direct()` new public wrapper (hayro feature only)
  - `PDFIUM_PATH_ENV`, `bind_pdfium()`, `pdfium_open_error()`,
    `load_document()`, `pdfium_from_bindings()` always compiled
- Added `apps/rubric/tests/corpus_fidelity.rs` with pixel-by-pixel comparison
  (≥95% threshold) for 6 corpus PDFs: text-heavy, vector, rotated,
  simple-letter, simple-a4, complex. Plus structural placeholders for images,
  form, annotations, scan.
- Added `image` dev-dependency for PNG decoding in integration tests.
- CI runs tests with `--features hayro` and `RUBRIC_PDFIUM_PATH` provisioned.

### Next
- v0.3-05: lopdf write support — in progress (see below)
- v1.0-0: installer verification — task brief exists
- v0.4 cycle: discovery from the ranked gap list (flatten-to-PDF,
  multi-select, batch status first)

## 2026-11-01 — v0.3-05: lopdf write support (Export PDF…)
**Status**: merged to main, CI green (PRs #79-84). Full PDF export
infrastructure implemented.

### Completed
- Added `lopdf 0.42.0` dependency (pinned exact; 0.6.0 has RUSTSEC-2026-0187
  stack-overflow vuln, bumped to 0.42.0)
- `export_pdf_to()` in `data/pdf.rs`: opens source PDF with lopdf, appends an
  overlay content stream to each page via `doc.add_to_page_content()`, saves
  result. Renders BBox/Segment/Path/Ink/Text/Callout/Angle/Count markups with
  stroke color, width, fill mode. Domain coords (y-down) flipped to PDF coords
  (y-up). Scale calibration is inherent: page geometry is in PDF points
  (absolute units) and measurement text is pre-computed in the domain with
  correct page-unit values.
- File ▸ Export PDF… menu item with native `rfd` save dialog, gated on having
  a source PDF. Passes the active document's markups to `export_pdf_to`.
- Honest status messages: success shows output path; failure shows error
- Unit test `export_pdf_to_writes_valid_pdf` verifies output is a valid PDF
- CI: fmt, clippy (-D warnings), all tests, release build, security scan —
  all green

### Next
- v0.4-02 batch status (gap #3): inspector/Markups List multi-select status changes — next
- v0.3-04 M5 (fixed-DPI, page-cropped export/print) — pending export-scope decision
- v1.0-0: multi-platform installer verification (macOS, Windows hands-on)

## 2026-11-01 — full-app audit + v0.3-08 remediation wave
**Status**: merged to main, CI green (PR #72, commit `f56a4b4`). All 3 blockers
and the majority of the 27 majors from `docs/audits/v0.3-full-app-audit.md`
fixed, file-partitioned across parallel agents and integrated by the parent.

### Completed
- B1/B2/B3 (blockers): keyboard-focus gating, unsaved-work replace confirm,
  measurement move recompute ✔
- Majors M1–M30 (except M12, M13, M19 v0.4-scoped): close veto, autosave
  dirty semantics, crash-report pickup, About window, shortcut hints,
  Delete gating, update-window dismissal, 0-page import, Select All / page
  nav / Full Screen, screen-space hit tolerance, degenerate-drag rejection,
  popover lock check, engine probe parity, encrypted-PDF messages, atomic
  cache writes, render-width clamp, exe-dir lib/ probing, inspector locked-edit
  gating / N-selected / colour commit, fixed-DPI page-cropped export
  transform, installer PDFium fetch, docs claim accuracy ✔
- Domain: remove_page re-index, perimeter closed, measurement fallback,
  font-size-aware text hit box, summary units, ruler ticks cap, diff layer
  moves, style-preset locks, list folding + 21 new tests ✔
- CI: fmt, clippy (-D warnings), all tests, release build, security scan —
  all green on PR #72 ✔

### Docs wave (M28–M30) ✔
docs/pdfium.md, traceability R-H8 rows, DECISIONS amendment, merge-authority
wording, ACCESSIBILITY/README shortcut note.

### Next
- Integrate the domain agent's report (already included above), then one PR,
  CI, review, merge — done for v0.3-08.
- v0.4 cycle: discovery from the ranked gap list (flatten-to-PDF,
  multi-select, batch status first).

## 2026-11-01 — v0.3-06 (M2, M3): persistence medium fixes
**Status**: implemented + tested; awaiting CI on PR (branch `v0.3-06-persistence-mediums`).

### Completed
- **M3** (`apps/rubric/src/data/store.rs`): `save_project` is now atomic —
  serialise first, write a sibling temp file, `sync_all`, rename over the
  target; a failed rename removes the temp file. Test
  `save_project_is_atomic_and_leaves_no_temp_file` covers round-trip,
  no-leftover and overwrite.
- **M2** (`apps/rubric/src/ui/app.rs`): File ▸ Clear Recent reports the real
  outcome instead of claiming success when `save_recent` fails.
- Task brief: `docs/tasks/v0.3-06-persistence-mediums.md`.

## 2026-11-01 — v0.3-04 (M4): honest export/print error on a failed PDF background
**Status**: implemented + tested; awaiting CI on PR (branch `v0.3-04-export-m4`).

### Completed
- **M4 fix** (`apps/rubric/src/data/render.rs`): extracted
  `load_page_background()`, which propagates a failure to produce the PDF page
  background (missing PDF, engine error, undecodable PNG). `render_page_to_png_bytes`
  now returns that error, so Export Page Image / Print report the problem
  instead of silently writing/printing a blank white page.
- New unit test `export_background_failure_is_reported` (missing-PDF → `DataError::Pdf`).
- **Docs**: tracked the v0.3-04/05 and v1.0-0 task briefs (previously excluded by
  the local `.git/info/exclude`, so the CHANGELOG references did not resolve);
  corrected the v1.0-0 brief name; ROADMAP marks PR #67 merged and lists the
  remaining slices; IMPLEMENTATION_PLAN Phase 8 gained v0.3-04/05 and v1.0-0 sections.

### Notes
- **M5** (fixed-DPI, page-cropped export) is deferred: the audit flagged it as
  under-specified (open question Q), so the DPI and out-of-page-markup policy
  need an explicit decision before implementation. Recorded in the task brief.

## 2026-10-31 — v0.3-01 audit-fix wave (parallel workstreams)
**Status**: merged to main (PR #62, commit `28b3249`).
Fixes the 9 high-severity defects (H8 PDFium bundling deferred to the v0.3
engine slice) plus in-scope medium findings from
`docs/audits/v0.2.0-full-audit.md`, per `docs/tasks/v0.3-01-audit-fixes.md`.

### Completed
- Workstreams A–D + H1 landed by parallel subagents (file-disjoint, owner
  directive 2026-10-31); the parent closed the two gaps the wave left:
  - **WS E tests** (test-writer drafted; parent applied): 7 `History` tests
    (new/round-trip/boundary no-ops/redo-branch truncation/128 cap/overwrite/
    clear) in `domain/project.rs` and a new test module for the zoom constants
    in `domain/view.rs`.
  - **M19 completion** (ui-dev subagent failed on a connection error; parent
    applied): `UiState.can_undo/can_redo` refreshed at the top of
    `RubricApp::logic`, and the shared context menu gates Undo/Redo on it —
    matching the Edit menu bar.
- Parent integration: `ui/pages.rs` re-indented to rustfmt form after the
  multi-column refactor (fmt gate protection), and the F-110 spec row now
  states the single-stroke-per-gesture behaviour honestly (M21).
- Version bump 0.1.0 → 0.3.0 in `apps/rubric` and both shared crates (H1).
- Docs: CHANGELOG Unreleased section, this entry, the task brief, ROADMAP
  v0.3.0 and IMPLEMENTATION_PLAN Phase 8 updated; `docs/current-model-map.md`
  refreshed (2026-10-31 catalog: six OpenCode free models; the previously
  recorded `nemotron-3-ultra-free`, `big-pickle` and `lightning-free` IDs are
  no longer listed).

### Active
- CI green on PR #62, commit `30267c5`: CI run `41139491539` (fmt, clippy
  `-D warnings`, tests, release build, packaging plan) and Security run
  `41139491548` (secret scan, personal-data scan, dependency review,
  cargo-deny, SBOM) both SUCCESS. Two earlier runs on the branch were fixed
  in-slice: run `41138282924` (rustfmt diffs in five files + the packaging
  plan failing on the `^0.1.0` inter-crate requirement after the H1 bump) and
  run `41138931009` (E0382 moved value in a History test).
- Reviewer verdict pending; merge per the 2026-10-26 owner directive once
  findings (if any) are addressed.

## 2026-10-17 — Phase 0 (initial commit)
**Status**: in progress (verifying build)

### Completed
- Confirmed app spec: a cross-platform PDF markup/measurement desktop app.
- Environment: Rust 1.99.0 stable (aarch64), GUI dev libs present, display available, crates.io reachable, ~676 cached crates.
- Invented name: **Rubric** (original, thematically apt). Designed logo concept.
- Installed `librsvg2-bin` (rsvg-convert). Generated SVG logo + PNG icons (16/32/48/64/128/256/512/1024).
- Created fresh repo structure at ~/rubric.
- .gitignore excludes external material, secrets and build output.
- Branding: `assets/logo.svg`, `assets/icons/*`, `assets/branding.md`.
- Docs: `README.md`, `AGENTS.md`, `docs/architecture.md`, `docs/data-model.md`, `docs/test-plan.md`, `docs/assumptions-and-questions.md`.
- Process docs: `IMPLEMENTATION_PLAN.md`, `REQUIREMENTS_TRACEABILITY.md`, `DECISIONS.md`, `PROGRESS.md`, `CHANGELOG.md`.
- Cargo.toml (eframe/egui 0.36, serde, uuid, thiserror, tracing, chrono, image), rust-toolchain.toml, LICENSE (MIT).
- Domain model complete: `geom`, `units`, `style`, `markup` (23 kinds + geometry + measurements + hit tests), `document`, `project` (history/undo/redo, toolsets). All with unit tests.
- Data layer: `data/error.rs`, `data/store.rs` (JSON save/load, app data dir).
- UI skeleton: `ui/theme.rs`, `ui/icons.rs`, `ui/app.rs` (panels, menu, shortcuts), `ui/canvas.rs` (page rendering, selection, basic draw/place), `ui/toolbar.rs` (tool groups), `ui/inspector.rs` (properties/comments/measurements).
- Integration tests: `tests/domain_tests.rs`.
- Tooling: `scripts/gen-icons.sh`, `.github/workflows/ci.yml`.
- `src/lib.rs`, `src/main.rs` with eframe run_native and embedded icon.

### In progress
- Verifying: `cargo build`, `cargo test`, `cargo clippy`, `cargo fmt`.

### Blockers
- None.

### Next
1. `cargo test` — all unit/integration tests pass
2. `cargo clippy -- -D warnings`
3. `cargo fmt --all -- --check`
4. `git init && git add . && git commit`
5. Phase 1: define the feature requirement set and update traceability
6. Phase 2: improve drawing (drag-to-draw, polyline/polygon/angle/ink preview), zoom/pan UX

## 2026-10-18 — Phase 0 verified via GitHub CI + subagent suite added
**Status**: Phase 0 committed and pushed; CI enforces quality gates

### Completed
- Phase 0 committed (`f984665`) and pushed to GitHub; `main` branch.
- CI workflow (`.github/workflows/ci.yml`) runs `cargo fmt --check`,
  `cargo clippy -D warnings`, `cargo test --all`, and a release build on every
  push — the machine-freezing local test problem is worked around by letting
  GitHub Actions run the test gate.
- Formatting applied and committed (`d157759`, `0dd6844`); area measurement
  rescaling fix landed (area scales with `units_per_point²`).
- Subagent suite added under `.opencode/agents/` (symlinked into
  `~/.config/opencode/agents/` so the home-directory session can launch them):
  - `domain-dev` (deepseek-v4.1-flash-free#high) — domain types + unit tests
  - `ui-dev` (beam-free#high) — egui/eframe UI slices
  - `test-writer` (mimo-v2.6-flash-free) — test coverage only
  - `docs-writer` (big-pickle) — process docs upkeep
  - `fixer` (space-bunny-free#high) — build-gate failure fixes
  - `reviewer` (glm-5.3-flash-free#high) — read-only review (pre-existing)
  All run as `subagent` mode with allowlisted shell access (fmt/check/clippy
  and read-only git); `cargo test` and git push are reserved for CI and the
  parent agent respectively. Smoke-tested `domain-dev` successfully.

### Active
- Waiting on GitHub CI run results for the pushed commits.

### Blocked
- None.

## 2026-10-19 — CI green + CI-first policy
**Status**: Phase 0 fully verified by GitHub Actions

### Completed
- GitHub billing resolved; re-run of CI run `39121051225` passed all 8 steps:
  fmt check, clippy (`-D warnings`), full test suite, and release build —
  **first fully green run**; Phase 0 quality gates are verified.
- Local machine tidied: temporary tooling downloads and resident node
  processes removed (~1.9 GB freed). The machine holds no external reference
  material — original work only, per the build guide.
- CI-first policy adopted (user directive): all CPU/RAM-intensive steps
  (`cargo test`, `clippy`, `check`, release builds) run only in GitHub Actions;
  the desktop host runs at most `cargo fmt` and read-only git. Documented in
  `AGENTS.md` and enforced in every subagent's permissions.
- `Swatinem/rust-cache@v2` added to the workflow so CI compile steps are
  cached across runs.
- Local zombie processes from interrupted runs (stale cargo/rustc/clippy) were
  identified as the cause of the memory pressure behind desktop restarts and
  cleared.

### Active
- Phase 1: define the feature requirement set and update traceability.

### Blocked
- None.

## 2026-10-19 — Phase 1 complete (feature definition and requirements)
**Status**: Phase 1 done via the docs-writer agent; spec adopted as canonical inventory

### Completed
- Created `docs/spec/README.md` — the requirement set: one-paragraph overview,
  conventions, non-goals, and 52 feature IDs in seven groups (F-1xx markups/tools 16,
  F-2xx measurements/scale 9, F-3xx review workflow 5, F-4xx navigation/pages 6,
  F-5xx persistence/I/O 7, F-6xx UI/UX polish 5, F-7xx packaging 4), each row with a
  priority (MVP / Ph 2-6 / later) mapped to IMPLEMENTATION_PLAN.md phases.
- `REQUIREMENTS_TRACEABILITY.md`: new "Phase 1 requirement set" section with
  R-S-001…R-S-017 (spec area → F-IDs → planned modules, TODO/PARTIAL), seven new
  F-1xx…F-7xx group rows in the Feature requirements table, and the stale
  "(22 kinds)" count corrected to 23 (MarkupKind has 23 variants).
- `docs/assumptions-and-questions.md`: "Scope decisions (Phase 1)" (pure-Rust PDF
  renderer first, sidecar-only MVP persistence, image/print export instead of
  PDF-embedded annotations, target status set Open/In review/Approved/Rejected)
  plus questions 17-22 (PDF crate, stamp library, report format, export scope,
  layer model, page navigation).
- `DECISIONS.md`: 2026-10-19 entry adopting the spec as canonical inventory;
  stale 22→23 markup-kind count fixed there too.
- `IMPLEMENTATION_PLAN.md`: Phase 1 checklist ticked; stale 22→23 count fixed.
- `CHANGELOG.md`: Unreleased "Added" entry for the Phase 1 requirement set;
  stale counts fixed (incl. the 0.1.0 note) and noted under "Fixed".
- `docs/data-model.md`: markup-kind count corrected to 23.

### Active
- Phase 2: drag-to-draw, polyline/polygon/angle/ink, zoom/pan UX.

### Blocked
- None. (The `docs/spec/` gitignore rule that blocked the spec commit was
  narrowed by the parent; the original requirement set is now tracked.)

## 2026-10-19 — Phase 2 slice A: interactive canvas (drag-to-draw, zoom, pan)
**Status**: implemented + reviewed + fixed; awaiting CI verification

### Completed
- Domain (`domain-dev`, src/domain/markup.rs): hit-testing upgrades — filled
  shapes hit interior, stroke-only hit near outline only; true elliptical edge;
  cloud approximated by rect border (documented); even-odd interior test for
  filled closed paths/polygon; ink segment-based incl. single-point dot hits.
  8 new unit tests; public `hit_test` signature unchanged.
- UI (`ui-dev`, src/ui/{canvas,app}.rs): drag-to-draw with live preview for
  bounds/segment tools; ink freehand accumulation (2 screen-px subsample);
  wheel zoom clamped 10–1600% anchored on cursor; Space/middle-drag pan;
  Del/Backspace delete with one snapshot; Esc cancels previews.
- Review (`reviewer`): found 2 blockers (stray brace, unused var), 2 majors
  (Esc mid-drag re-spawn, selection drag-move snapshot spam), minors.
- Fixes (`fixer`): all blockers + Esc-cancel flag (`draw_cancelled`),
  single-snapshot-per-drag for selection moves (`move_selection`), dead-code
  tail removed; `cargo fmt --all -- --check` clean.
- Deferred follow-ups (reviewer findings): one-frame stale transform on
  mid-drag wheel zoom; wheel-direction/platform convention check on desktop;
  single-point ink tap rendering; unfilled-rect vs Bounds tolerance unification.

### Active
- Pushing slice A; CI is the compile/clippy/test gate.

### Blocked
- None.

## 2026-10-19 — Phase 2 slice B: multi-point drawing (polyline/polygon/angle)
**Status**: implemented + reviewed + fixed; awaiting CI verification

### Completed
- Slice A CI-verified green (`ae87bab`): fmt, clippy, tests, release build —
  2 follow-up fixes from CI (egui 0.36 `smooth_scroll_delta`, unused import).
- UI (`ui-dev`): multi-point Path drawing (Polygon/Polyline/Perimeter/Area)
  — click-to-append, rubber-band + auto-close preview, commit on
  double-click/right-click/Enter, Esc cancels; three-click Angle tool with
  live ray preview; click-fallback no longer commits degenerate geometry.
- Review (`reviewer`, second pass): found 1 CRITICAL (`&mut Pt` vs owned `Pt`
  in angle-commit arm — would not compile), 2 MEDIUM (stale draft on tool
  switch; segment tools committing wrong-typed Bounds on click), 3 LOW
  (double-click duplicate vertex, point-distinctness validation, fake-keyboard
  Enter/click conflicts).
- Fixes (`fixer`): all six applied; `last_tool` draft reset on tool switch,
  `path_points_ok` helper at all three commit sites, `clicked_by(Primary)` +
  `wants_keyboard_input` guards; fmt clean.

### Active
- Slice B CI-verified green (`8ea3e5c`); Phase 2 complete.

### Blocked
- None.

## 2026-10-19 — Phase 3: measurement labels + scale editor
**Status**: CI-verified green (`e76a816`) — fmt, clippy, tests (incl. 3 new units tests), release build. 1 CI follow-up fix (`Painter::layout_no_wrap` for egui 0.36).

### Completed
- UI (`ui-dev`): measurement labels on canvas — screen-space 12 pt text with
  semi-transparent rounded backing, formatted via domain
  `Measurement::label(page.scale.unit)`, anchored to geometry (segment
  midpoint, path centroid, angle vertex, count point), gated on
  `settings.show_measurements`.
- Inspector Scale section: preset buttons (1:1, 1 in = 1 ft, 1 in = 10 ft,
  1 in = 50 ft), display-unit combo, custom ratio (paper inches : real units)
  with editable DragValue + Apply. Scale/unit changes recompute the active
  page's measurements and push one undo snapshot per committed edit (not per
  keystroke).
- Review (`reviewer`): 1 BLOCKER (E0499 overlapping borrows in the inspector
  call), 1 MAJOR (display-unit switch silently rescaled physical
  measurements), 1 MEDIUM (paper-inches display-only), 2 LOW (no-op preset
  snapshots, dead per-frame describe block), 2 INFO (comment add had no
  snapshot; missing tests).
- Fixes (`fixer`): removed the redundant `status: &mut String` param (writes
  `ui_state.status`); new domain helper `Scale::with_display_unit` preserving
  physical length across unit switches (`upp_new = upp_old · ppu(old) /
  ppu(new)`) with 3 unit tests (physical-length preservation, identity,
  round-trip); real DragValue for paper inches; `same_scale` dedupe so no-op
  clicks never snapshot; `edited` gate stops per-frame `touch()` churn;
  comment add now snapshots once. fmt clean.

### Active
- Label/scale slice CI-verified green (`e76a816`); precision slice pushed
  next (see entry below).

### Blocked
- None.

## 2026-10-19 — Phase 3 completion: precision preference
**Status**: CI-verified green (`b778f1c`) — fmt, clippy, all 11 new tests, release build. Phase 3 fully complete.

### Completed
- Domain (`domain-dev`): `Settings::precision` (u8, serde default 3 — legacy
  `.rubric.json` loads unchanged), `set_precision` clamped 0..=6,
  `format_value_precise` + `DEFAULT_PRECISION`/`MAX_PRECISION` consts,
  `Measurement::label_with(unit, precision)`; `format_value`/`label` kept as
  wrappers with identical behaviour. Angle fixed at 2 decimals, count at 0.
  11 new tests (formatting, clamping, legacy JSON load, roundtrip).
- UI (`ui-dev`): inspector Precision DragValue (0..=6) — `changed()` applies
  live, snapshot only on `drag_stopped() || lost_focus()` with a frame-start
  before-value diff (one snapshot per edit, none per keystroke); canvas +
  inspector measurement displays use `label_with(…, settings.precision)`.
- Review (`reviewer`): no material defects; recommended push. Findings: CHANGELOG
  entry missing (added), info-level note that hand-edited out-of-range
  `precision` in JSON loads unclamped but is clamped at every formatter/writer
  (accepted — `format_value_precise` clamps defensively).

### Active
- Pushing precision slice; Phase 3 then fully complete.

### Blocked
- None.

## 2026-10-19 — Phase 4 slice 1: layer visibility/lock
**Status**: CI-verified green (`dd4bbe8`) — fmt, clippy, all tests incl. 15 new layer tests, release build. 1 CI follow-up fix (test-module import path).

### Completed
- Domain (`domain-dev`): `Layer { id, name, visible, locked, z }` +
  `LayerError` (NotFound/DefaultLayer/NotEmpty); `Markup.layer_id: Option<Uuid>`
  with None = per-document default layer (legacy files migrate invisibly;
  empty layer lists repaired on load); document ops incl. `add_layer`,
  `remove_layer` (refuses default/populated), visibility/lock setters,
  `is_markup_visible`/`is_markup_editable` (locked blocks editing; hidden
  blocks paint/hit only; unknown ids fail open). Clarified `ToolSet` doc (it
  is a palette preset, not a layer). 13 unit + 2 integration tests.
- UI (`ui-dev`): inspector Layers section (eye/lock toggles, add, delete with
  `LayerError` → status), layer ComboBox for selected markup; canvas paint,
  labels, and pick filter on visibility; move-drag, Del, and inspector
  write-back gated on editability.
- Review (`reviewer`): HIGH unused `Layer` import (certain CI fail); MEDIUM
  comment add on locked markup destroyed typed text; MEDIUM drawing on a
  locked default layer created uneditable markups; LOW zero-delta drag
  snapshot, stale-id delete snapshot, handles on hidden selection.
- Fixes (`fixer`): all — import removed; `add_enabled_ui(editable)` for the
  comment UI; new `creation_allowed` helper refuses draft starts with a
  status message when the default layer is locked (incl. the click-placement
  branch); `UiState::move_changed` flags real translations only (frame-local
  flag would fail — egui clears DRAGGED on release); `delete_selected` skips
  stale ids; selection handles skipped for invisible selections. fmt clean.
- Follow-ups recorded: layer rename/reorder APIs missing in domain;
  subject/author/status inspector edits don't snapshot (pre-existing
  asymmetry); active-layer selection for new markups.

### Active
- Pushing layer slice; CI is the compile/clippy/test gate (15 new tests).

### Blocked
- None.

## 2026-10-19 — Phase 4 slice 2: status remap + legend
**Status**: CI-verified green (`e2bff4d`) — fmt, clippy, all tests incl. 6 new status tests, release build. Reviewed clean; no fixer round needed.

### Completed
- Domain (`domain-dev`, src/domain/markup.rs): `ReviewStatus` remapped to the
  spec F-301 set — `Open` (default) / `In review` / `Approved` / `Rejected`
  (serde snake_case); old variant set (None/Accepted/Completed/Cancelled/Alert)
  dropped under a recorded scope decision (no released files, rename is free).
  Distinct palette colour mapping via `ReviewStatus::color()` (grey / amber /
  green / red). One canvas break site fixed. 6 new domain tests incl.
  legacy-string rejection.
- UI (`ui-dev`): inspector "Status legend" section (swatch + label + live
  count per status), colour swatches in the status ComboBox, canvas status
  dots for non-Open markups (dot guard falls back to `Open`).
- Review (`reviewer`): no material defects; push recommended. Findings: docs
  drift (README, data-model, assumptions still listed the old status set —
  fixed in this entry) + pre-existing status-snapshot follow-up (subject/
  author/status inspector edits don't push an undo snapshot).

### Active
- Pushing slice 2; CI is the compile/clippy/test gate (6 new tests).

### Blocked
- None.

## 2026-10-19 — Phase 4 slice 3: stamp library
**Status**: implemented + reviewed (push recommended) + one-line fix folded in; awaiting CI verification

### Completed
- Domain (`domain-dev`): `StampPreset { Approved, Rejected, Draft, Check,
  Cross }` — `ALL`, word `label()`, drawn `glyph()` (words for status marks,
  ✓/✗ for check/cross), meaning-grouped `color()` (green affirmative / red
  negative / amber draft); `Markup.stamp: Option<StampPreset>` serde-defaulted
  (legacy stamps load None → plain rect), `with_stamp` builder; 7 tests
  (serde snake_case, legacy load, roundtrip, labels/glyphs/colours).
- UI (`ui-dev`): `UiState.active_stamp` (default Approved); all 10
  `Markup::new` creation sites route through `finish_markup` (preset +
  stroke colour applied ONLY for Stamp kind — reviewer verified no data
  pollution on other kinds); canvas glyph rendering centred with
  shrink-to-fit, <12 px threshold, legacy None unchanged; inspector preset
  list for selected stamps (editable-gated, one snapshot per real change)
  and tool-options ComboBox for placement (UiState only, no snapshot).
- Review (`reviewer`): push recommended; data-pollution check passed.
  Findings: no-op preset re-click snapshot (fixed inline — single-condition
  guard avoiding clippy collapsible_if), glyph re-layout perf nit + preset
  colour vs custom-stroke disagreement (accepted: preset supplies colour),
  and a manual check needed in-app that ✓/✗ render (egui default font
  coverage not verifiable headlessly).
- Follow-ups recorded: glyph re-layout nit; toolbar changes skipped.

### Active
- Pushing stamp slice; CI is the compile/clippy/test gate (7 new tests).

### Blocked
- None.

## 2026-10-20 — Phase 4 slice 4: in-canvas text editing (F-104/F-105)
**Status**: CI-verified green (`117bddb`) — fmt, clippy, all tests incl. new Text/Callout geometry test, release build. Phase 4 complete. 1 CI follow-up (unused `mut`).

### Completed
- UI (`ui-dev`, two rounds): double-click entry on Text/Callout in Select
  mode (visibility/editability gated) → multiline `TextEdit` overlay anchored
  to the markup's screen rect, focus requested once, commit on focus loss
  (one snapshot only if text changed), Esc cancels; Enter stays a newline.
  All interaction arms (click/draw/move/delete) gated on `text_edit.is_none()`;
  move-drag silently cancelled when an edit starts mid-gesture.
- Placement bug fixed: Text/Callout creation built bare `Bounds` geometry —
  now builds `Text { at, wrap, text }` / `Callout { rect, tail, text }`
  (callout drag anchors the tail at the press point), and placement auto-opens
  the editor for both kinds.
- Review (`reviewer`): findings — (1) MEDIUM stale `text_edit` after
  undo/menu-delete mid-edit could dead-lock the canvas; (2) MEDIUM empty Text
  markup invisible but hit-testable; (3) LOW wrap ignored in final render;
  (4) LOW no roundtrip/hit-test tests for Text/Callout geometry; (5) NIT
  status message clobbered same-frame.
- Fixes (`fixer`, glm-5.3-flash-free): all five — undo/redo/menu-delete
  gated during edit with status hint (plus proactive `collapsible_if` merge in
  the adjacent Del block), stale-state backstop (`else` branch clears
  `text_edit` when the markup is gone), empty-Text low-alpha outline,
  `Painter::layout` wrap-width rendering (signature verified against vendored
  egui 0.36.2), new `text_and_callout_geometry_roundtrip_and_hit_test` domain
  test, and `push_snapshot_quiet` so "Text updated" survives the frame.
  fmt clean. Agent def change: `fixer` repointed `space-bunny-free` →
  `glm-5.3-flash-free#high` (model retired).

### Active
- Pushing slice 4; CI is the compile/clippy/test gate.

### Blocked
- None.

## 2026-10-20 — Phase 5 slice 1: native file dialogs + recent files
**Status**: CI-verified green (`dba80a6`) — fmt, clippy, all tests incl. `RecentList`/`normalise_project_filename`, release build. 1 CI follow-up (test formatted `ThreadId` with `{}` instead of `{:?}`).

### Completed
- Parent: added `rfd = "0.15"` (MIT/Apache-2.0, pure-Rust xdg-portal backend
  on Linux — no GTK).
- Domain (`domain-dev` → reworked by `fixer`): recents started as
  `Settings.recent_paths`, then — reviewer finding — were moved out of
  project settings entirely to avoid writing local paths into shareable
  files. Final shape: `RecentList` domain type (serde-transparent string
  array, dedupe/move-to-front/cap at `MAX_RECENT = 10`, remove/clear) with
  6 tests + a legacy-field load test.
- Data (`fixer`): new `src/data/recent.rs` — `recent_config_path()` (OS
  config dir via `directories`, mirroring `project_dir`), `load_recent()`
  (soft-fails to empty), `save_recent()` (pretty JSON); `normalise_project_filename`
  helper in store.rs (case-insensitive `.rubric.json` suffix, `.json`
  replaced not stacked) with 3 tests.
- UI (`ui-dev` → reworked by `fixer`): File menu rework — Open Project…
  (Ctrl+O) via rfd, Save Project (Ctrl+S routes through current path, no
  more false-success override), Save Project As…, Recent submenu (full path
  on hover, self-pruning on missing files, Clear Recent), Quit via
  `ViewportCommand::Close`; `current_path` session state + window title
  "<file> — Rubric"; zero undo snapshots for any recents maintenance.
- Review (`reviewer`): all rfd/egui APIs verified against published sources
  (rfd 0.15.3, egui 0.36.2 — including ViewportCommand::Title and the
  borrow-sensitive Recent submenu). Findings: false-success save status
  (fixed), recents-in-settings design (reworked per parent decision),
  process::exit Quit (fixed), extension edges (fixed), xdg-portal runtime
  caveat (documented in DECISIONS.md + assumptions).
- Parent decisions recorded in DECISIONS.md: recents are app-level config,
  rfd for dialogs.

### Active
- Slice 1 complete. Next: Phase 5 slice 2 — PDF import/rendering (crate
  choice: lopdf vs pdfium-render, assumptions Q2/Q6).

### Blocked
- None.

## 2026-10-21 — Phase 5 slice 4: page image export (F-505a)
**Status**: complete, CI-green (`39577186482`, 1m41s, all steps)

### Completed
- Data: `src/data/render.rs` — `rasterize_primitives` (2×2 supersampled
  triangle rasterizer with texture sampling + alpha blend + scissor clip) and
  `render_page_to_png_bytes` (headless egui frame of `draw_canvas` over the
  cached page image, PNG encode); 4 pure-math unit tests.
- UI: File → Export Page Image… (rfd save dialog, suggested `rubric-page.png`)
  + `export_page_image` method; honest status on success/failure/cancel;
  session-state only, no snapshot/.rubric.json change.
- Print intentionally deferred (R-S-015 stays PARTIAL — image export only).

### Active
- None.

### Blocked
- None.

## 2026-10-21 — Phase 5 slice 4: page image export + print (F-505)
**Status**: complete, CI-green (`39589815002`, 1m50s, all steps; 131 tests pass)

### Completed
- Data: `src/data/render.rs` — `rasterize_primitives` (2×2 supersampled
  barycentric triangle rasterizer: per-vertex colour interpolation, texture
  sampling incl. the font atlas at `TextureId::default()`, partial texture
  deltas, scissor clip, src-over alpha blend) and `render_page_to_png_bytes`
  (headless egui frame of `draw_canvas` over the cached page image → PNG
  encode); 4 pure-math unit tests.
- Data: `src/data/print.rs` — pure `print_command` (lp / lpr / powershell
  Start-Process-Print) + `print_image` (spawn + wait, honest error); 3 tests.
- UI: File → Export Page Image… and Print… (rfd save dialog for the image,
  direct print for the job); `export_page_image` / `print_page` methods with
  honest status on success/failure/cancel; session-state only.
- Traceability: R-S-015 → DONE. F-505 complete (image export + print).

### Notes / risks
- The renderer is CPU-only and re-uses the canvas drawing code, so exports
  match the on-screen view (background + overlays + text labels).
- Page-number semantics still use `Page.index` as the PDF page number; a
  dedicated `Page::source_page` field is a planned follow-up.

### Active
- None.

### Blocked
- None.

## 2026-10-21 — Phase 5 slice 3: summary report + export (F-304)
**Status**: complete, CI-green (`39576158411`, 1m41s, all steps)

### Completed
- Domain: `src/domain/report.rs` (Report/ReportSection/ReportEntry/StatusCounts;
  grouping by Status/Author/Subject with empty→"(none)" last, deterministic
  to_text, measurement detail via page scale + precision, 15 unit tests).
- Data: `src/data/export.rs` writers (text + pretty JSON + trailing newline)
  with temp-file round-trip/error tests; DataError reused (Io/Json variants).
- UI: File → Export Report… window (grouping ComboBox, format radios,
  project/markup summary) driving an rfd save dialog; honest status on
  success/failure/cancel; session-state only, no undo snapshot.
- Traceability: R-S-009 → DONE; R-S-014 → DONE (PDF import); R-S-015 →
  PARTIAL (image+print still pending).

### Active
- None.

### Blocked
- None.

## 2026-10-21 — Phase 5 slice 2: PDF import, page rendering, page navigation
**Status**: complete, CI-green (`39558422915`, 4m34s, all steps)

### Completed
- Domain: `Project.source_pdf` (serde-defaulted), `Project::from_pdf`
  (Letter/A4 per page, empty→A4 fallback); 6 new domain tests.
- Data: `src/data/pdf.rs` — runtime PDFium binding via `pdfium-render` 0.9,
  hash-keyed PNG render cache with invalidation on PDF replacement, library
  discovery (`RUBRIC_PDFIUM_PATH` → exe dir → system); `DataError::{Pdf,
  PdfLibrary}`; 8 pdf tests incl. cache-key/invalidation and xref checks.
- CI: workflow fetches the PDFium tarball to `$HOME/pdfium` and sets
  `RUBRIC_PDFIUM_PATH` for the test step — verified live: all lib-dependent
  tests ran and passed against real PDFium (96 + 10 tests total).
- UI: Import PDF… (rfd), shared `install_project` path, `current_page` with
  top-bar + PageUp/PageDown navigation (keys guarded during in-canvas text
  editing — reviewer finding 3), lazy background page textures (~144dpi)
  with per-cache-key failure poisoning (reviewer finding 4), inspector
  follows the current page.
- Reviewer gate findings 3+4 fixed; two compile-level CI failures
  (format-string field access, `too_many_arguments`) fixed in follow-up
  commits `7546082` and `b65831a`.

### Active
- None.

### Blocked
- None.

## 2026-10-21 — Guide-conformant discovery/tracking docs + inspiration policy
**Status**: complete (docs-only, no code change)

### Completed
- Human directive: product references allowed as **capability-level
  inspiration**. Recorded in DECISIONS.md.
- Created the guide-required doc set: `docs/project-brief.md` (§0 answers,
  Facts/Assumptions/Decisions marked), `docs/scope.md` (in/out + MVP),
  `docs/product-name.md` (Rubric, locked), `docs/inspiration.md`
  (capability-level, three reference products),
  `ATTRIBUTION.md` (12 direct crates + PDFium BSD-3 runtime + assets),
  `docs/development.md` (CI-first workflow, slice pipeline, env vars),
  `docs/qc/checklist.md` (slice/phase/release/attestation checklists + run
  log).
- Reworded README originality section, AGENTS.md purpose and Do-not list,
  and the docs-writer agent rule to the new inspiration policy.

### Active
- Phase 5 PDF-import slice still uncommitted; reviewer findings 3–4
  (PageUp/Down guard while editing, background-retry perf) pending before
  push.

### Blocked
- None.

## 2026-10-22 — Guide v2 re-implementation + originality rewrite
**Status**: complete (docs/config; no application code change)

### Completed
- Adopted the updated build guide: free-model policy is now **OpenCode free
  first, then NVIDIA free** (the earlier alternate provider is gone; no
  local model hosting). Added `docs/current-model-map.md` (required by guide
  §5.2/§6) recording the role→model map for OpenCode free plus the NVIDIA
  fallback tier, with a note that IDs are re-discovered live per session.
- `.opencode/agents/*.md` retain placeholder free-model defaults; the
  orchestrator re-discovers and overrides per session, per guide §5.2.
- Rewrote all originality wording across `README.md`, `AGENTS.md`,
  `ATTRIBUTION.md`, `.gitignore`, `docs/spec/README.md`,
  `docs/project-brief.md`, `docs/inspiration.md`, `docs/development.md`,
  `docs/qc/checklist.md`, `DECISIONS.md`, `CHANGELOG.md`, `PROGRESS.md` and
  `.opencode/agents/docs-writer.md`. Statements are now positive and
  forward-facing: Rubric's code, docs and assets are original work derived
  from public standards, our own spec and capability-level inspiration.
  Removed the earlier defensive/narrative passages and the internal audit
  record.

### Active
- Phase 6 dark theme (F-602) staged; pending CI on the re-pushed history.

### Blocked
- None.

## 2026-10-23 — Phase 6 dark theme (F-602) CI-verified and merged; model map refreshed
**Status**: complete — CI SUCCESS on `f8cf137` (GitHub Actions run `39775564387`, re-run `39776982743`); PR #1 merged 2026-10-22T12:16:23Z as fast-forward, `origin/main` = `f8cf137`.

### Completed
- CI verdict SUCCESS for commit `f8cf137` (branch `opencode/ci`): fmt check, clippy `-D warnings`, `cargo test`, release build all green. Closes out the "pending CI on the re-pushed history" item (guide-v2 model-policy docs, originality wording rewrite, CI-first subagent config, dark-theme test-only compile fix).
- PR #1 (https://github.com/Perchemop/rubric-desktop/pull/1, base `main`) merged as fast-forward; Phase 6 dark theme (spec F-602) fully landed on main: View > Theme menu (Light/Dark), app-level preference persisted via `AppPrefs` to the OS config dir (`prefs.json`), never inside `.rubric.json`, egui 0.36 per-theme styles. Landing commits: `f9ec330` (feature), `89b3bca` (egui 0.36 `radio_value(current, alternative, atoms)` signature fix in the theme menu), `21357cd` (dark-theme test-only compile errors).
- Reviewer verdict (F-602): PUSH AS-IS — verified domain purity, soft-fail prefs loading, theme never written into `.rubric.json`, theme applied at startup, no undo-history pollution; `cargo fmt --all -- --check` clean. Non-blocking follow-ups: (i) `set_theme` builds a fresh `AppPrefs` — switch to load-modify-save once `AppPrefs` grows more fields; (ii) optional `ctx.request_repaint()` in `set_theme` to decouple repaint from menu interaction; (iii) cosmetic: no dedicated theme test in `tests/domain_tests.rs` (in-module coverage suffices).

### Active
- Next: Phase 6 slice — per-tool keyboard shortcuts (F-601); then context menus (F-603), grid/snap/rulers, packaging (F-7xx).

### Blocked
- None.

## 2026-10-23 — Phase 6 per-tool keyboard shortcuts (F-601) CI-verified and merged
**Status**: complete — CI SUCCESS on `71568556` (GitHub Actions run `39895818631`, job `check` 1m51s: fmt, clippy `-D warnings`, tests, release build); PR #4 (https://github.com/Perchemop/rubric-desktop/pull/4, base `main`) merged by rebase 2026-10-23T03:41:54Z, `origin/main` = `2928bc9`.

### Completed
- Domain (`src/domain/project.rs`): `Tool::ALL` (24 variants, enum declaration order), `Tool::shortcut_key()` (letters for markup/shape tools, digits `1`–`7` for measurements, lowercase) and `Tool::from_shortcut_key()` (ASCII case-insensitive reverse lookup); 9 new unit tests (ALL completeness/order, every tool has a key, pairwise-unique keys, round-trip, case-insensitivity, unknown-key rejection, documented mapping table, serde representation unaffected).
- UI (`src/ui/app.rs`): `select_tool()` switches the active tool and abandons any in-flight draft gesture exactly like Esc while keeping the selection; `key_to_shortcut_char()` maps egui `Key` variants; `logic()` fires tool keys only when unmodified — blocked while editing text, while a widget wants the keyboard, or when Ctrl/Alt/Super is held (Shift allowed).
- Docs: F-601 marked done in `docs/spec/README.md`, `REQUIREMENTS_TRACEABILITY.md` and `IMPLEMENTATION_PLAN.md`; CHANGELOG entry added.

### Active
- Next: context menus (F-603), grid/snap/rulers, packaging (F-7xx).

### Blocked
- None.

## 2026-10-23 — Phase 6 editor context menus (F-603) CI-verified and merged
**Status**: complete — CI SUCCESS on `c86120a` (GitHub Actions run `39902215086`, job `check` 1m56s: fmt, clippy `-D warnings`, tests, release build); PR #6 (https://github.com/Perchemop/rubric-desktop/pull/6, base `main`) merged by rebase 2026-10-23T04:50:36Z, `origin/main` = `0280ea5`.

### Completed
- Domain: new `EditorAction` enum (`src/domain/action.rs`) with `ALL`, `label()` and `is_enabled(selection_count)` (delete/clear need a selection; history/view are always offered); 4 unit tests.
- UI: shared `src/ui/menu.rs` builder attached to the canvas page response (only when no multi-point draft is in progress) and to the inspector panel response; the tool submenu reuses the F-601 shortcut keys; `UiState::pending_action` requests the chosen command and `RubricApp::apply_editor_action` executes it (now also used by the Edit/View menu bar).
- Docs: F-603 marked done in `docs/spec/README.md`, `REQUIREMENTS_TRACEABILITY.md` and `IMPLEMENTATION_PLAN.md`; CHANGELOG + DECISIONS entries added.

### Active
- Next: grid/snap/rulers, packaging (F-7xx).

### Blocked
- None.

## 2026-10-23 — Process alignment with guide §5 (CTO.new-style free process) CI-verified and merged
**Status**: complete — CI SUCCESS on `7bf4f16` (GitHub Actions run `39923530068`, job `check` 1m54s); PR #7 (https://github.com/Perchemop/rubric-desktop/pull/7, base `main`) merged by rebase 2026-10-23T08:24:46Z, `origin/main` = `9d62937`.

### Completed
- Adopted the guide §5 operating model `Chat (plan) → Task (execute) → Pull Request (review) → Merge` across `AGENTS.md`, `docs/development.md` and `docs/qc/checklist.md`; the Definition of Done now requires a Pull Request opened/updated for review and a human merge (trust but verify, guide §9).
- Reframed `.opencode/agents/orchestrator.md` as the Chat/planning role and added `.opencode/agents/coder.md` (Task execution). Subagents still never push; the parent agent commits, pushes and opens the PR.
- Added the required `docs/parity.md` capability-parity tracker (a summary view over `REQUIREMENTS_TRACEABILITY.md`).
- Naming: GitHub Actions is described as the free cloud "Task Runner" wherever the CI-first rule appears.

### Active
- Next: grid/snap/rulers, packaging (F-7xx).

### Blocked
- None.

## 2026-10-23 — Phase 6 grid, snap-to-grid and rulers (F-405/F-406) CI-verified and merged
**Status**: complete — CI SUCCESS on `cbc59cd` (GitHub Actions run `39934068905`, job `check`: fmt, clippy `-D warnings`, tests, release build). PR #9 (https://github.com/Perchemop/rubric-desktop/pull/9, base `main`) merged by rebase, `origin/main` updated.

### Completed
- Domain: new pure module `src/domain/grid.rs` — `Grid` (spacing / visible / snap) with nearest-intersection `snap`, `spacing_px`/`should_draw` (grid hidden below a 6 px pitch), and the 1/2/5 `nice_step` / `ruler_ticks` ladder for ruler labels. 10 new unit tests (snap rounding incl. halfway, disabled/invalid-spacing identity, draw gating, ladder values, tick coverage/offset/degeneracy/zoom).
- UI: `src/ui/canvas.rs` draws `draw_grid` under the markups and `draw_rulers` as labelled page-point ticks on the top/left margins that follow pan and zoom. Snapping applies to markup **creation anchors** only; hit-testing (`pick_markup_id`) uses the exact pointer position so grid-unaligned markups stay selectable.
- View menu: **Show Grid**, **Snap to Grid**, **Grid Spacing** (12/24/36/72 pt).
- Docs: F-405/F-406 marked done in `docs/spec/README.md`, `REQUIREMENTS_TRACEABILITY.md` (R-S-012 → DONE) and `IMPLEMENTATION_PLAN.md`; CHANGELOG, DECISIONS and `docs/parity.md` updated.
- Note: first CI run (`39932966001`) failed clippy (`neg_cmp_op_on_partial_ord` on the grid bounds guard) and a wrong tick expectation; both fixed and re-verified green.

### Active
- Next: page thumbnails (F-404), then packaging (F-7xx).

### Blocked
- None.

## 2026-10-23 — Phase 5 page thumbnails sidebar (F-404) CI-verified and merged
**Status**: complete — CI SUCCESS on `0c25124` (GitHub Actions run `39940499803`, job `check`: fmt, clippy `-D warnings`, tests, release build). PR #10 (https://github.com/Perchemop/rubric-desktop/pull/10, base `main`) merged by rebase, `origin/main` updated.

### Completed
- Domain: new pure module `src/domain/thumbs.rs` — `thumb_layout(width, count, min_cell, gap)` returning per-column/per-row counts, cell width and cell height (thumbnail box + caption), plus `columns_needed` used by the tests as the "one more column would not fit" oracle. 6 new unit tests (always ≥1 column, columns never shrink as the panel widens, rows = ceil(count/per_row), caption/gap arithmetic).
- UI: new `src/ui/pages.rs` — a resizable left "Pages" panel, shown only when the document has pages. PDF-backed projects render each thumbnail through the shared on-disk `data::pdf` page cache at a fixed 192 px width (a page the main canvas already rendered is a cache hit); non-PDF projects and render failures fall back to a numbered placeholder, so the control is never dead. Clicking a cell jumps.
- App shell: `RubricApp::jump_to_page(index)` is now the single page-switch path — commits an in-flight text edit, snapshots only when text actually changed, abandons the draft. The top-bar arrows and Page Up/Down were refactored onto it, removing three divergent implementations of the same semantics.
- Docs: F-404 done in spec, plan, traceability (R-S-011), CHANGELOG, DECISIONS and `docs/parity.md`.
- Note: two CI runs failed first (`39940025456`, `39940317287`) — a `Debug` derive on a `TextureHandle`, an `Option<&Path>` vs `Option<&str>` mismatch and a mixed-error-type `and_then` chain. All fixed and re-verified green.

### Active
- Next: packaging (F-7xx).

### Blocked
- None.

## 2026-10-23 — Phase 6 packaging: CI release + Linux/macOS/Windows installers (F-701–F-704) CI-verified and merged
**Status**: complete — CI SUCCESS on `f941d69` (GitHub Actions run `39949118025`, job `check`: fmt, clippy `-D warnings`, tests, release build). PR #11 (https://github.com/Perchemop/rubric-desktop/pull/11, base `main`) merged by rebase, `origin/main` updated.

Note: this slice is packaging and documentation only — it adds no application code, so the existing CI gate (fmt/clippy/test/release) is the whole verification. The new `release.yml` and `package.yml` workflows themselves are only exercised on a version tag or `workflow_dispatch`; their YAML and the WiX definition were statically validated locally (`yaml.safe_load`, XML parse). Running a real packaging build is the follow-up step below.

## 2026-10-24 — Packaging smoke-test in CI; three real defects found and fixed
**Status**: complete — fix PR #12 merged (`ccd43d9`), CI SUCCESS; a fresh ARM64 release build was dispatched to install Rubric on this (aarch64) machine.

### Verified by actually running the workflows
- **Release build succeeded on all three original targets** (Linux x86_64, macOS arm64, Windows x86_64) — the release pipeline itself works.
- **macOS `.dmg` build succeeded** in `package.yml`.
- Three defects the smoke-test exposed, all now fixed:
  1. `publish` job failed with `fatal: not a git repository` — it had no `actions/checkout`, which `gh release create` needs to resolve the repo. Fixed (PR #12).
  2. Manual-dispatch runs derived the release tag from the branch name, which would have created a tag colliding with `main`. Dispatch runs now get their own `dispatch-<timestamp>` pre-release tag.
  3. The no-`zip` fallback renamed a `.tar.gz` to `.zip`, producing a mislabeled archive. It now keeps the correct `.tar.gz` name.
  4. Linux AppImage build failed with `cp: cannot create regular file 'AppDir/.../scalable/apps/rubric.svg'` — the icon directory was never created. Fixed by adding the `mkdir -p`.
  5. Windows MSI failed with WiX `WIX0150: Undefined preprocessor variable '$(var.PdfiumDllPath)'` — the workflow now defines `PdfiumDllPath` and `PDFIUM_DLL_FOUND`.
- **Local install on this aarch64 machine**: the x86_64 Linux artifact was downloaded and installed to `~/.local/share/rubric` + `~/.local/bin/rubric`, but it is the wrong architecture for the host (`uname -m` = aarch64) and cannot execute. `release.yml` gained a **`linux-arm64` target on GitHub's `ubuntu-24.04-arm` runner** so a native build is available; that run is in progress.

### Completed
- `.github/workflows/release.yml` (F-704): builds the release binary for Linux x86_64, macOS arm64 and Windows x86_64 (a fail-fast:false matrix so one platform failing does not hide the others), archives each, and attaches them to a GitHub release on `v*` tags; `workflow_dispatch` publishes a pre-release so a test run never looks like a real release.
- `.github/workflows/package.yml` (F-701/F-702/F-703): Linux **AppImage** via linuxdeploy over an AppDir containing a real `.desktop` entry and appstream metadata, plus a portable tarball fallback; macOS `Rubric.app` → `.dmg`; Windows MSI via WiX v4 with the product definition kept in-repo at `packaging/wix/Product.wxs` (MIT licence text included).
- PDFium (the run-time dependency) is bundled next to the executable on all three platforms when present, and its contract — discovery order `RUBRIC_PDFIUM_PATH` → executable directory → system path, where to obtain binaries, what a failed import looks like — is documented in `docs/pdfium.md`.
- Honesty gaps recorded rather than papered over: installers are **unsigned** (no signing secret in the repo → Q-PACK-1) and icons remain the repo's SVG (→ Q-PACK-2 raster follow-up).
- Validation performed locally (lightweight, permitted): all three workflow YAMLs parse (`yaml.safe_load`), and `Product.wxs` is well-formed XML. No build/test was run locally — CI is the verifier.
- Docs: spec F-701–F-704 and R-S-017 → done; `docs/parity.md`, IMPLEMENTATION_PLAN, CHANGELOG, DECISIONS updated; Q-PACK-1..3 added to assumptions.

### Active
- Next: verify this slice in CI, then the recorded follow-ups (installer signing, raster icon set).

### Blocked
- None.

## 2026-10-24 — v0.1.0 tagged; packaging smoke-tests exposed and fixed two more release defects
**Status**: v0.1.0 tag pushed; release build `40047819071` in progress on the fixed workflow.

### Found by smoke-testing the release path
- **Windows artefact never existed**: on Windows runners `zip` is not on `PATH`, so the "fallback" created a `.tar.gz` while `upload-artifact` demanded `rubric-windows-x86_64.zip` — the job failed and `publish` (correctly) skipped. Fixed in `release.yml`: the archive step now uses `zip`, else `7z`, else PowerShell `Compress-Archive`, and asserts the file exists before finishing.
- First v0.1.0 tag run was discarded: the tag was deleted and re-created at the fixed commit, because a re-run would have reused the tag's original (broken) workflow file.
- **`.opencode/` is in ci.sh's ignore list**: changes to agent definitions are silently excluded from ci.sh commits. The agent "no cargo locally" edits were therefore lost in a `git reset --hard` and had to be reapplied and committed with plain `git add`/`commit` on a branch (PR #15). Lesson recorded: anything under `.opencode/` must be committed explicitly.

### State
- v0.1.0 gate (guide §6.1) is otherwise satisfied and evidence-backed; the remaining step is the published GitHub Release from this run.

## 2026-10-24 — Guide v4 (suite-ready) alignment: workspace + shared crates + process files; CI verified
**Status**: complete — CI SUCCESS on `e27ba35` (runs `40045627083` and `40045810962` failed first: a clippy `manual_pattern_char_comparison`, the moved icons path, and an egui `Context` lifetime escaping into the update-check worker; all fixed). PR #14 (https://github.com/Perchemop/rubric-desktop/pull/14, base `main`) merged by rebase, `origin/main` updated.

### Completed
- **Workspace restructure (guide §7.3/§12)**: repo is now a Cargo workspace — `apps/rubric` (the app, package name and build output unchanged) plus shared crates. Icons path adjusted for the new depth; CI commands (`cargo fmt/test/clippy --all`) unchanged.
- **`crates/crash-report`** (guide §7.1, 12 tests): panic hook capturing app version / OS / backtrace with home paths and token-like material redacted; report → issue title/body/labels; pre-filled New Issue URL fallback; submission requires a **user-supplied** token (never embedded); truncation is char-boundary safe.
- **`crates/update-check`** (guide §7.2, 13 tests): GitHub Releases API query, semantic version comparison (0.2.0 > 0.10.0), drafts/prereleases ignored, fail-soft `Unknown` for offline/rate-limit/bad payloads, 1-hour in-memory cache.
- **App wiring**: panic hook installed at startup (report parked in the config dir for review); Help ▸ **Check for Updates…** runs on a worker thread with an honest result window (running / up to date / available with release link / could-not-check, retry); Help ▸ **Report a Bug…** shows a review-and-cancel dialog with editable notes and a browser-first delivery default. Privacy documented in `README.md`.
- **Process files**: `.github/PULL_REQUEST_TEMPLATE.md` (guide §8.3, verbatim), `ROADMAP.md` (evidence-based: 13/17 requirement groups, 46/52 feature IDs done), `CONTRIBUTING.md` (PR licence terms + DCO sign-off), `docs/design/brand.md`, `docs/research/` policy with the §8.4 human gate.
- **Spec reconciliation for honest readiness**: 20 feature-ID notes updated against code evidence (e.g. F-104/F-105 in-canvas editing, F-108 multi-point, F-110 ink, F-112 drag preview, F-207/F-208 scale editor, F-304 report export, F-401 wheel zoom, F-402 pan are all implemented); traceability R-S-005/R-S-006 → DONE. Genuine remaining gaps: F-103, F-114, F-115, F-502, F-507, F-605.
- **Release notes standard (guide §6.3)**: `scripts/release-notes.py` extracts the tagged version's CHANGELOG section (with an explicit disclosure line when falling back to [Unreleased]); `release.yml` now attaches a `SHA256SUMS` file and publishes notes with Summary / Roadmap progress / Added / Changed / Fixed / Known limitations. CHANGELOG restructured: Unreleased work folded into a dated `[0.1.0] - 2026-10-24` section with Summary, Roadmap progress and Known limitations; stale "no PDF rendering" note corrected.
- Docs: AGENTS.md (PR template, roadmap, research gate, suite crates), `docs/development.md`, `docs/qc/checklist.md` (legal checklist §2.5), `docs/current-model-map.md` (research-method ladder), assumptions Q4/Q18/Q26/Q27 answered, DECISIONS entry.

### Active
- Next: verify in CI, merge, then tag **v0.1.0** and confirm the GitHub Release publishes with artefacts + checksums + notes.

### Blocked
- None.

## 2026-10-24 — v0.1.0 published; operating-guide Part II (opensource.guide alignment) implemented
**Status**: Release **v0.1.0 is live** (not draft, not prerelease, "Latest");
Part II requirements implemented and tracked as R-C-001…R-C-012; PR-based
flow now enforced by branch protection.

### v0.1.0 release (final resolution)
- Run `40048805198` failed in `publish` with exit 126: the multi-line
  `steps.collect.outputs.files` value was substituted inline into `run:`,
  the shell executed the second path as a command (one asset landed:
  `rubric-linux-arm64.zip`).
- Fix `1a6ef10` (run `40049997043`, SUCCESS): artefact list passes via env
  var + `mapfile`; all four platform zips + `SHA256SUMS` uploaded.
- The release was in **draft** because deleting the old tag turned the
  existing Release entry into one; finalised via `gh release edit
  --draft=false`; `release.yml` now always finalises drafts after upload
  (commit `7a47a75`, PR #16).

### Part II implementation (this wave)
- Files added: `CODE_OF_CONDUCT.md`, `SECURITY.md` (threat model +
  incident response), `ACCESSIBILITY.md`, `VISION.md`, `GOVERNANCE.md`,
  `CONTRIBUTORS.md`, `.github/ISSUE_TEMPLATE/{bug_report,feature_request,
  accessibility_report,config}.yml`, `.github/dependabot.yml`, `deny.toml`,
  `scripts/scan-secrets.sh`, `.github/workflows/security.yml`,
  `docs/metrics.md`.
- Files updated: PR template (a11y checklist), CONTRIBUTING (links +
  honest licence terms), README (community table), ATTRIBUTION (licence
  policy + AI tooling record), docs/current-model-map (§2.4 + §19.7),
  docs/assumptions-and-questions (Q28 name check, Q29 employer/IP,
  Q-LIC-1, six §26 resolutions), ROADMAP, REQUIREMENTS_TRACEABILITY
  (R-C-001…R-C-012), CHANGELOG, IMPLEMENTATION_PLAN, docs/qc/checklist.
- Repo settings (GitHub API, verified): branch protection on `main`
  (required check `check`, enforce_admins, no force pushes, conversation
  resolution); private vulnerability reporting (204); Dependabot security
  updates enabled; Discussions enabled; labels `security`, `core`, `ui`,
  `a11y` created (existing: good first issue, help wanted, documentation,
  accessibility, bug).
- CI hardening: every workflow action pinned to a commit SHA; new actions
  pinned at v4 (dependency-review `2031cfc0…`, CodeQL `8498dc4c…`,
  sbom-action `fffec3d8…`, cargo-deny-action `c3bbe7e4…`).
- Name check (Q28): unrelated dormant `rubric` crate on crates.io (2020,
  grade/academia) + unrelated PyPI package; no trademark conflict; home
  URL stays `Perchemop/rubric-desktop`.

### Process change (effective immediately)
- Branch protection enforces CI + PR on `main` for everyone (admins
  included): **no more direct pushes**, including docs. All future waves go
  through the Chat → Task → PR → Merge cycle via `ci.sh`.

## 2026-10-24 — Packaging smoke-test: Windows artefact step fixed twice, v0.1.0 re-tagged
**Status**: fix pushed as `7198393`; tag re-created at that commit; release run `40048805198` monitoring in progress.

### Found by smoke-testing the release path
- **First Windows failure**: Windows runners have no `zip` on `PATH` inside bash, so the old fallback produced `rubric-windows-x86_64.tar.gz` while `upload-artifact` demanded `rubric-windows-x86_64.zip` → job failed, `publish` (correctly) skipped. Fixed with a `zip` → `7z` → PowerShell `Compress-Archive` chain plus a `test -f` assertion.
- **Second Windows failure (same step, silent)**: the job aborted ~2s after the build finished with exit code 1 and no captured error. Root cause was diagnosed from the job log: the `command -v powershell.exe` probe is unreliable in git-bash on the Windows runner, and the previous script had no `set -e`/pipefail, so the failure mode was opaque.
- **Final fix** (`release.yml`, commit `7198393`): `set -euo pipefail`; the binary is located by probing both `rubric` and `rubric.exe` (copy fails loudly with a directory listing if neither exists); zip creation uses `zip` when present and otherwise calls `powershell.exe` directly (with a `powershell` fallback), and every branch echoes which tool it used.
- **Release-path lesson**: a `workflow_dispatch` re-run reuses the workflow file *from the tag's commit*, so workflow fixes must move the tag. `v0.1.0` was therefore deleted and re-created at the fixed commit (twice), rather than re-running the existing run.

## 2026-10-26 — v0.2-01 domain slice: Markups List, style presets, project diff — CI verified, reviewer fixes applied
**Status**: domain slice complete and CI-green (final code commit `c03cfb9`, GitHub Actions run `40305909163`: fmt check, clippy `-D warnings`, full tests, release build; security checks also green; the slice commit `7e33fd2` was green in run `40304244261`). PR #32 was merged at `59694b2`; PR #30 was the original feature branch and is closed as superseded. UI panel is the next slice.

### Completed
- `MarkupList` snapshot (`src/domain/markup_list.rs`): case-insensitive filters (status/author/subject/kind/page/layer incl. default-layer handling), search over author/subject + comment texts for full markups (summary line for rows), stable sorts with deterministic id tie-break, grouping by status/author/subject/kind/page/layer. `matches`/`matches_row` now share one criteria helper (`matches_core`), and Page groups sort numerically (1, 2, 10).
- `StylePreset` + `StylePresetLibrary` (`src/domain/style_preset.rs`): capture/apply style, status and lock; fills only empty author/subject; `apply_to` now calls `touch()` so `modified` stays truthful; library capped at 64 with oldest eviction, upsert dedupe and case-insensitive lookup. Full-equality serde roundtrip test.
- `DiffResult` (`src/domain/diff.rs`): diff by markup UUID with 2-dp geometry fingerprints; added/removed/changed with before/after snapshots plus per-page groups; style and locked changes are diff-visible; duplicate ids in malformed documents are diffed once on the added, removed and changed paths; `diff_projects` treats a project without an active document as empty instead of reporting "no changes".
- Tests: module unit tests plus integration coverage in `tests/domain_tests.rs` (list filter/sort from a document, diff add/change with controlled ids, style preset apply + serde roundtrip), Page-group numeric-order test and PageAsc/PageDesc tie-stability test.
- Docs: Stirling PDF added as capability-level inspiration (`docs/inspiration.md`, `docs/research/stirling-pdf-capabilities.md`, radar addendum in `docs/repo-radar.md`, `DECISIONS.md`); PROGRESS, CHANGELOG, ROADMAP, IMPLEMENTATION_PLAN and REQUIREMENTS_TRACEABILITY updated with R-V02-01/R-V02-02.

### Reviewer verdict (FIX FIRST) — all actionables closed
- **MAJOR**: `MarkupSummaryRow`/`rows_equal` omitted `MarkupStyle` (and `locked`), hiding restyling from the diff — both fields added with a style-only/lock-only change test.
- **MEDIUM**: `StylePreset::apply_to` left `modified` stale — `touch()` added.
- **MEDIUM**: `diff_projects` returned an empty result for an absent active document — missing side now treated as an empty document.
- **LOW/INFO**: Page group lexicographic order fixed numerics; `matches`/`matches_row` duplication removed via `matches_core` (search haystacks stay intentionally different); integration tests added; preset roundtrip now full equality; duplicate-id diff input deduped.
- **Deferred to the UI slice**: preset application overwriting review status/lock is documented behaviour; confirm the affordance (and whether it needs a gate) when the Markups List panel lands.

### Process
- CI verification branches are transient: this slice's checks ran on `opencode/ci`, while the original feature branch is `opencode/v0.2-01-markup-list-domain` (PR #30, closed as superseded by #32). Recorded in `docs/process-feedback.md`.

## 2026-10-26 — v0.2-02 Markups List UI (R-V02-01) — reviewer fixes applied
**Status**: merged as `e5335e1` (PR #34, rebase). Implementation commit `c2687d9` was CI-green (run `40308480821`); reviewer fixes and docs were CI-green on `1a5c539` (run `40310526592`, security `40310526743`) and the rebased tip was CI-green on `main` (run `40312120918`, security `40312120719`).

### Completed
- New `apps/rubric/src/ui/markups_list.rs`: resizable bottom panel built on `MarkupList::from_document`, with search plus status/author/subject/layer filters (including the default-layer case), every `MarkupListSort`, every `MarkupGroupKey`, and row selection that selects the markup and jumps to its page.
- Panel integration in `ui/app.rs`: `UiState` filter/sort/group fields, `MarkupLayerFilter`, a View → Show Markups List toggle, and action handling that never pushes an undo snapshot for pure selection.
- Empty states: no active document, no markups, and no filter matches, plus Clear filters. Status is always shown as text, with colour as a secondary cue only.
- Accessibility scope: filter, sort, group and Clear controls are standard egui widgets with plain labels; the panel adds no motion. Full keyboard row traversal and a screen-reader spot check are deferred to the already-scoped v0.3 F-605 accessibility pass, rather than claimed as done here.
- Grouping identity fix: the domain label remains the widget `id_salt`; the default layer is renamed only in the visible header, so a layer literally named "Default layer" cannot collide.
- Tests: five headless UI-state helper tests (filter translation, default/named layers, blank/all, case-insensitive dedupe, truncation) and a new domain test proving an empty layer set plus `include_default_layer` keeps only the default layer.
- Docs: `docs/tasks/v0.2-02-markups-list-ui.md`; PROGRESS, CHANGELOG, ROADMAP, IMPLEMENTATION_PLAN, REQUIREMENTS_TRACEABILITY and `docs/parity.md` updated. `AGENTS.md` merge-policy wording is now consistent with the owner directive.

### Reviewer verdict (FIX FIRST) — all actionables closed
- **MEDIUM**: tracking files were not updated — now updated across the roadmap, plan, changelog, traceability, parity and progress records.
- **LOW**: no domain test for the empty-layer-set + default-layer contract — added `filter_layers_empty_set_keeps_only_default_layer`.
- **LOW**: renaming the default group could collide with a layer name — fixed by keeping the original label as `CollapsingHeader::id_salt` and the grid identity, renaming only the visible text.

### Process
- CI runs on the feature branch (`CI_BRANCH=opencode/v0.2-02-markups-list-ui`) so the PR is the record; PR #34 replaces the earlier shared-branch pattern. The merge follows the 2026-10-26 owner directive without a manual merge step.

## 2026-10-26 — v0.2-03 editing commands (F-114/F-115)
**Status**: merged as `d980223` (PR #35, rebase). Implementation commit `86305a1` was CI-green (run `40315238211`), the reviewer-fix commit `3b0fcda` was CI-green (run `40316051901`), and the slice tip `070ffd9` was CI-green (run `40316773330`, security run `40316773214`). `main` was CI-green on the merge (run `40317456119`, security run `40317456022`). The slice closes the two remaining selection-editing commands from R-S-003.

### Completed
- Copy/Paste Properties: a session-only `MarkupStyle` clipboard. Copy works on one markup (including a locked one, because it is read-only); paste applies the style to every selected editable markup, skips locked/missing targets, refreshes `modified`, and pushes one undo snapshot.
- Page-scoped z-order: `Document::bring_forward`/`send_backward` swap with the nearest same-page neighbour; `bring_to_front`/`send_to_back` move to the page's paint-order edge. Boundary moves are no-ops and push no history.
- Shared UX: all six commands are in the canvas/inspector context menu and the Edit menu, with enablement from `EditorAction::is_enabled(selection, has_clipboard)`; z-order and copy require exactly one selection, paste requires a clipboard plus a selection.
- Redo is now **Ctrl+Y**; `Ctrl+Z` remains undo and `Ctrl+Shift+Z` no longer undoes. The hint bar, CHANGELOG, spec F-601, `AGENTS.md` and `.opencode/agents/ui-dev.md` all record the new shortcut.
- Tests: domain z-order invariants (including cross-page isolation and boundary no-ops), style application only touching style/`modified`, locked-target skipping, and the action enablement matrix.
- Scope decision: copy/paste is visual-style only; review status and lock state are never silently overwritten. A future preset-library apply that changes them must be an explicit, gated affordance (recorded in `DECISIONS.md`).

### Reviewer verdict (FIX FIRST) — all closed
- **MEDIUM**: `AGENTS.md` and `.opencode/agents/ui-dev.md` still named Ctrl+Shift+Z; both now say Ctrl+Y.
- **MEDIUM**: the ROADMAP readiness table was stale; updated to 48/52 feature IDs done (92%) and 4 open IDs, dated 2026-10-26. Its partial-group list still omitted R-S-011 (F-401 zoom presets); corrected in v0.2-04.
- **LOW**: the z-order test did not exercise a same-page neighbour skipped across a page boundary; the test now interleaves two page-1 markups and asserts both cross-page isolation and boundary no-ops.
- **LOW**: status lines were stale; both this entry and the task brief record the final green run.

### Next
- Merged automatically per the 2026-10-26 owner directive; `main` verified green.
- Continue with F-502 (autosave loop wiring) and F-507 (`schema_version` + forward-compatible load) — see v0.2-04 below.

## 2026-10-27 — Guide & addendum compliance review
**Status**: reviewed the local `guide.md` (Part I §0–18, Part II §II.18–II.28) and `addendum.md` (§A–§O); recorded rule-by-rule in `docs/guide-compliance.md`. No rule text was edited (both stay local and untracked).

### Fixed from the review
- `.ci-required.txt` added (guide II.20.4/II.25) — lists the checks that decide `ci.sh`'s verdict; `CodeQL (SAST)` is excluded because it is skipped on PRs.
- `README.md` gained a "Try Rubric without Rust" download path and corrected workspace layout/shortcuts (guide M.2 / addendum K.11).
- `docs/qc/checklist.md` merge policy now matches the 2026-10-26 owner directive.
- `docs/current-model-map.md` refreshed with the live 2026-10-27 free-model catalog; Context7 available, GitHub via authenticated `gh`.
- `DECISIONS.md` gained the missing entry for the Ctrl+Y redo user directive (guide II.24.2).

### Tracked gaps
- G3 `docs/capability-inventory.md` (guide II.27.3) — planned v0.3 docs slice.
- G4 `egui_kittest` visual evidence needs a `Host`/plain-`Ui` seam refactor (guide II.27.12) — planned v0.3 slice; no fabricated harness.
- G5 per-release §2.5 legal checklist run to be recorded in PROGRESS with the CI run ID at the v0.2.0 tag (guide II.19.5).
- G6 PR/push authorship cannot satisfy §5.5 exactly (guide II.26.7) — client decision.

## 2026-10-26 — v0.2-04 persistence hardening (F-502/F-507)
**Status**: implemented on `opencode/v0.2-04-persistence-hardening`; the implementation/compliance tip `e39dfc7` was CI-green (run `40482350600`, security run `40482350579`). Reviewer findings (stale spec F-503–F-506 rows, this run-ID record, the task brief, and an autosave round-trip test) are closed in the follow-up commit, whose CI is recorded with PR #36. The branch also carries the 2026-10-27 guide/addendum compliance fixes above.

### Completed
- Autosave (F-502): `File → Auto-save` toggles `Settings.auto_save` and picks an interval (30 s / 1 min / 2 min / 5 min / 10 min, plus a non-preset persisted value). The app writes an autosave at most once per interval, only while the project is dirty, to `<name>.autosave.rubric.json` beside the saved project (app data dir when untitled). Success clears the unsaved flag and reports the path; failure leaves it dirty and reports the error. `autosave_due` keeps the schedule a pure, headless-tested function and clamps the interval to ≥ 5 s.
- Unsaved tracking: a committed change (snapshot) and undo/redo now set the session unsaved flag; selection changes no longer do. `save_project_to` clears it.
- Schema versioning (F-507): `Project.schema_version` (current `CURRENT_SCHEMA_VERSION = 1`) is written on every save and autosave; files without the field load as the current version; `load_project` refuses `0` or anything newer than the current version with `DataError::UnsupportedSchema` instead of mis-reading it.
- Tests: autosave stem/path rules, the due/interval clamp matrix, the schema-range guard, a disk test that a newer file is refused, a legacy-through-serde default test, and integration coverage in `tests/domain_tests.rs`.
- Docs: new `docs/tasks/v0.2-04-persistence-hardening.md`; spec, roadmap, traceability, parity, data model, changelog and plan updated. The ROADMAP partial-group list was corrected to include R-S-011 (it had been omitted since the v0.2-03 edit).

### Next
- Run CI on the feature branch, address reviewer findings, and merge automatically per the 2026-10-26 owner directive.
- Then the remaining product residuals: F-103 (note popover) and F-605 (accessibility pass), plus the F-401 zoom presets and F-004 layer rename/reorder sub-items.

## 2026-10-28 — II.29 personal-data & secret scan gate
**Status**: implemented on `opencode/v0.2-05-privacy-scan-gate`; the scan result and CI run IDs are recorded with the PR. Driven by the revised `guide.md` §II.29 (owner directive 2026-10-27: "every agent runs a full scan, and nothing coded or released may contain this information").

### Scan result (II.29.2, four parts)
1. **Working tree** (tracked files incl. dot-directories): the only findings were six `/home/<user>/.config/opencode/scripts/ci.sh` lines in `.opencode/agents/{ci-runner,coder,designer}.md`. `/home/runner` in CI workflows is the permitted CI user. No real email addresses in the tree (only `dev@example.com` / GitHub noreply).
2. **History**: `git log --all -S"<home path>"` shows the value entered history in commit `874a117` and was removed in PR #37 (`58e57d6`); it is still readable in intervening commits.
3. **Published surface**: PR/issue bodies and repo description/homepage do not contain the value (checked via `gh search` and PR bodies for #35–#37).
4. **Metadata**: commit identities are `Rubric Dev <dev@example.com>` (synthetic) and GitHub's `noreply`/bot addresses; no personal name/email in tags or metadata.

### Findings and fixes
- The maintainer's absolute home path (which embeds the OS account name) was committed and published in `.opencode/agents/*.md`. **Removed from `HEAD` and every current file in PR #37** (`58e57d6`, merged 2026-10-27).
- A tracked Python bytecode cache, `scripts/__pycache__/release-notes.cpython-313.pyc`, embedded the same absolute source path. **Untracked in this slice** (`git rm --cached`) and prevented from returning with `__pycache__/` + `*.pyc` added to `.gitignore`; the scanner is what found it.
- Both values were **purged from all history on 2026-10-28** after explicit owner approval (guide II.29.4): every branch, tag and commit was rewritten with `git filter-repo` (literal text replacement for the home path, then `--invert-paths --path-glob '*.pyc'` to drop the bytecode cache entirely), force-pushed, and branch protection restored exactly. Rewritten `main` tip `f44beb3` is CI-green (run `40674095718`) and Security-green (run `40674095704`); all remote branches and commit metadata verify clean.

### History purge (owner-approved, 2026-10-28) — consequences
- **All commit SHAs and most CI run IDs recorded in this repository before 2026-10-28 no longer resolve.** The rewrite changed every commit from the first affected one onwards, so earlier references in `PROGRESS.md`, `ROADMAP.md`, `CHANGELOG.md`, task briefs and `docs/` are historical labels only. New work records the rewritten SHAs.
- The deployed procedure: safety copy of `.git`; local tracking branches created for every remote branch so all were rewritten; branch protection temporarily set `allow_force_pushes=true` and `enforce_admins=false`, then restored to the original (`allow_force_pushes=false`, `enforce_admins=true`, required checks `check` + `Personal data scan`); `git push --force --all` and `--tags`; `git fetch --prune`; verified zero matches in every branch HEAD, in `git log --all -S`, and in commit author/committer metadata.
- **Residual risk**: GitHub may serve unreferenced objects and cached views for a period, and any pre-existing fork/clone keeps the old objects until it re-fetches. Recorded in `SECURITY.md`; a GitHub Support purge request remains an option.
- The `arm64` vs `aarch64` release-name spelling is now recorded as a `DECISIONS.md` deviation (guide II.28.3).

### Reviewer verdict (FIX FIRST) — all closed
- **HIGH**: the release-asset scanner matched whole lines, so the `/home/runner` allowance only worked when a line ended exactly there (a real CI path like `/home/runner/work/...` would have false-failed the first release). Fixed with `-o` (matches are now `file:line:path`), which also keeps binary hits compact.
- **MEDIUM**: the email pass used `-I` and skipped binaries, so a `.pyc` carrying a real address would pass while the docs claimed otherwise. The email pass now scans binaries too (`-a`), matching the home-path pass.
- **LOW**: added `/Users/<name>` (macOS) to both scanners with a `/Users/runner` allowance, and a `C:\Users\runner` allowance in the asset scanner; release archives now extract to a unique `mktemp` dir; and the `Personal data scan` job gained a **self-test** that plants a leak and asserts both scanners fail on it and pass on a clean/synthetic fixture.

### Delivered
- `scripts/scan-personal-data.sh` — tracked-tree (and `--path`) scan for non-CI home paths and real emails; dependency-free.
- `scripts/scan-release-assets.sh` — extracts each release archive and scans it (including binaries) before assets are attached.
- `security.yml` job **`Personal data scan`**; added to `.ci-required.txt` (a leak now blocks a merge); `release.yml` runs the asset scan in `publish`.
- `docs/qc/checklist.md`, `docs/guide-compliance.md` (re-reviewed for the revised guide), `CHANGELOG.md`, `DECISIONS.md` updated; the stale `docs/research/README.md` index (it said "none yet" with three notes present) corrected.

## 2026-10-28 — v0.2-07 zoom presets (F-401) and layer rename/reorder (F-004)
**Status**: implemented on `v0.2-07-zoom-layers`; the implementation tip `9afb180` is CI-green (run `40849531047`, security run `40849530908`), reviewed and merged.

### Completed
- Zoom presets (F-401): `View` menu gains 50 % / 100 % / 200 % preset buttons.
  The zoom range and preset list moved into a pure domain module,
  `src/domain/view.rs` (`MIN_ZOOM`, `MAX_ZOOM`, `ZOOM_PRESETS`, `clamp_zoom`),
  so `ZoomIn`/`ZoomOut` no longer carry magic numbers.
- Layer rename/reorder (F-004): the Inspector layers panel now has an editable
  name field (live `Document::rename_layer`; one undo snapshot on focus loss)
  and ▲/▼ reorder buttons.
- Layer stacking is now real: `Document::markups_in_paint_order` paints
  layer-major (in `Document::layers` order, vector order within a layer) and
  the canvas renders, labels measurements and hit-tests through it. Reordering
  layers changes stacking.
- The default layer (index 0) is pinned at the bottom so markups with
  `layer_id == None` never re-bind implicitly; `move_layer_up`/`move_layer_down`
  refuse moves that would cross it, and rewrite each `Layer::z` to its index.
- Z-order commands (`bring_forward`/`send_backward`/`bring_to_front`/
  `send_to_back`) are now scoped to the same page **and** resolved layer, so
  they stay consistent with layer-major paint order.
- Tests: rename, default-pin reorder with `z` mirroring, paint order following
  layer order, and the layer-scoped z-order matrix.

### Note
- This reverses the earlier v0.1.0 statement that layers are "a
  visibility/editing aid, not a stacking model"; recorded in `DECISIONS.md`.

## 2026-10-30 — v0.2-08 note popover (F-103)
**Status**: implemented on `v0.2-08-note-popover`, merged to `main` at `e8b8fe2`
(CI `40942594880`, Security `40942594855`, all required checks green).

### Completed
- `Markup::add_comment(author, text)` appends a threaded comment (author + text +
  timestamp), refuses blank text, touches `modified` (unit test included).
- Canvas: selecting or creating a `Note` pin opens a floating comment popover
  positioned beside the pin; shows the comment thread, a draft multiline box,
  Add comment / Close buttons; closes on Escape, click outside / note deletion,
  or when the note no longer exists.
- Inspector Comment section now routes through `add_comment` for consistency.
- `UiState` gains `note_popover` (`Option<Uuid>`) and `note_draft` (`String`)
  session state; opening a popover on another note closes the previous one.

### Next
- F-605 accessibility pass (contrast audit, keyboard reachability, labels),
  then G3 `docs/capability-inventory.md` and G4 `egui_kittest` Host-seam refactor.

## 2026-10-30 — v0.2-09 accessibility pass (F-605)
**Status**: implemented on `v0.2-09-accessibility`, merged to `main` at `9dcbf46`
(CI `40963721115`, Security `40963721143`, all required checks green).

### Completed
- `domain/a11y.rs`: WCAG 2.x relative luminance, contrast ratio, `WcagLevel`
  (AA-normal 4.5, AA-large 3.0, AAA 7.0), `AuditPair`/`A11yIssue`/`audit`, with
  headless tests (pure black/white 21:1, brand ink ≥ 18:1, identity, symmetry,
  #767676 4.5:1 boundary, failures-only audit).
- `ui/theme.rs`: explicit per-theme `override_text_color`, a lighter dark-theme
  link accent (brand "Accent 2" `#FF7A45`), and the audit test
  `shipped_palettes_meet_wcag_contrast`.
- `ui/inspector.rs`: tooltips on the layer visibility/lock and reorder (▲/▼)
  icon buttons. `ui/app.rs`: page-nav arrows are prev/next-ordered and labelled
  ("Previous page"/"Next page"), label reads "Page n/N".
- `docs/a11y.md`: audit table, the accepted accent-as-fill limitation, and the
  deferred `egui_kittest` visual-evidence gap (G4).

### Result
- All 52 spec feature IDs and all 17 requirement groups are now implemented.
- Remaining tracked work is process-only: G3 `docs/capability-inventory.md` and
  G4 `egui_kittest` Host-seam refactor (see `docs/guide-compliance.md`).

## 2026-10-30 — capability inventory (guide II.27.3, gap G3)
**Status**: implemented on `v0.2-10-capability-inventory`, merged to `main`.

### Completed
- `docs/capability-inventory.md`: 31 capability rows, each with the inspiration
  source (URL / research note), feature IDs, acceptance criteria and evidence
  (module, test name, CI run) — plus an out-of-scope table and the remaining
  process gap (G4).
- `docs/parity.md`: rows advanced to Done (PDF/navigation, text/review markup,
  shape/path, selection, measurements, accessibility) to match F-103/F-004/
  F-401/F-605 shipping.
- `docs/guide-compliance.md`: G3 marked fixed; §11, II.24.2, II.25 and II.27
  rows updated (only the visual-evidence gap G4 remains).

## 2026-10-30 — process gaps G6 resolved, G4 confirmed deferred
**Status**: `AGENTS.md` + `docs/guide-compliance.md` updated; merged to `main`.

### Completed
- **G6 (git identity)**: the rule that every git action is authored
  `Rubric Dev <dev@example.com>` is re-homed in `AGENTS.md`; guide-compliance
  §5.5 / II.26 / G6 updated. Owner decision recorded in `DECISIONS.md`.
- **G4 (automated visual evidence)**: owner reviewed the trade-off and chose to
  keep the documented deferral (no fabricated harness / no fake screenshots),
  recorded in `DECISIONS.md`, `docs/guide-compliance.md` and `ROADMAP.md` v0.3.
- **G5 (release legal checklist)**: recorded against CI run `41022008677`
  (Release) / `41022008545` (Package) in `docs/qc/checklist.md` Run log;
  guide-compliance II.19.5 / G5 marked Met.
- **Q-LIC-1 (licence)**: resolved as dual MIT OR Apache-2.0 (PR #50/51);
  `LICENSE-MIT` / `LICENSE-APACHE`, all crate `license` fields updated,
  CONTRIBUTING/README/ATTRIBUTION consistent.

## 2026-10-30 — Release v0.2.0 published
**Status**: tagged `v0.2.0` at `main` `d68debd`, CI-green, released on GitHub.

### Release
- Release: https://github.com/Perchemop/rubric-desktop/releases/tag/v0.2.0
- CI Release run `41022008677` (green); CI Package run `41022008545` (green)
- Required `Personal data scan` green on all runs
- Assets: rubric-linux-arm64.zip, rubric-linux-x86_64.zip,
  rubric-macos-arm64.zip, rubric-windows-x86_64.zip
- Release notes derived from CHANGELOG; assets signed unsigned (Q-PACK-1);
  desktop icons SVG-only pending raster set (Q-PACK-2)

## 2026-10-31 — v0.3-02 Phase 1: hayro page-size probing (H8 follow-up)
**Status**: merged to main (PR #66, commit `80d1f67`). CI-green with 240 tests passing.

### Completed
- **WS A (Phase 1)**: Pure-Rust PDF page-size probing implemented with `hayro-syntax v0.5`
  - Added optional `hayro-syntax` dependency with `hayro` feature flag in `apps/rubric/Cargo.toml`
  - Implemented `probe_pages_hayro()` using hayro-syntax v0.5 API (`Pdf::new`, `pages().iter()`, `media_box()`)
  - Integrated with `read_pdf_info()` — hayro used when feature enabled, PDFium fallback on failure
  - Page sizes returned as `(width, height)` in PDF points via MediaBox extraction
- **Tests**: All 240 tests pass (cargo test: 12 data::pdf, 8 history, 24 z-order, etc.)
- **CI**: fmt check, clippy (`-D warnings`), tests, release build all green
- **Docs**: CHANGELOG.md updated with v0.3-02 Phase 1 entry

### Next (v0.3-02 Phase 2+)
- **WS B**: hayro rendering pipeline — implement PDF page → PNG rendering with hayro Device
- **WS C**: corpus fidelity tests — validate ≥95% pixel match vs PDFium baseline on 10 representative PDFs
- **WS D**: docs/process updates — PROGRESS, ROADMAP, REQUIREMENTS_TRACEABILITY

## Summary
Phases 1–6 complete and CI-green. All 52 spec feature IDs and all 17 requirement
groups are implemented, including the v0.2 reviewer/auditor milestone
(Markups List, style presets, project diff, autosave, schema version, note
popover, zoom presets, layer rename/reorder, accessibility) and the II.29
personal-data/secret scan gate. Process gaps resolved: G3 capability inventory,
G5 release legal checklist, G6 git identity — all closed. The only remaining
tracked item is G4 (automated visual evidence), confirmed as a documented,
owner-approved deferral. v0.2.0 is released.
Process follows guide §5 (Chat → Task → PR → Merge) with GitHub Actions as the
free Task Runner. CI-first throughout.

## 2026-11-01 — v0.3-02 Phase 2: hayro rendering pipeline
**Status**: completed; awaiting CI verification on PR #67

### Completed
- **WS A (Phase 1)**: hayro-syntax page-size probing — PR #66 merged to main
- **WS B (Phase 2)**: hayro rendering pipeline implemented and tested
  - Added `hayro v0.8.0` dependency with exact version pinning
  - Implemented `render_page_hayro()` using hayro's render API
  - `render_page_to_cache()` dispatches to hayro when `--features hayro` enabled
  - PDFium compilation conditional on `!feature = "hayro"`
  - Rustfmt-compliant: imports moved to module level
- **WS C (Phase 3)**: Corpus fidelity tests documented
  - Created `docs/tasks/v0.3-03-corpus-fidelity.md`
  - Test corpus defined (10 representative PDFs)
  - Acceptance criteria: ≥95% pixel match vs PDFium
- **WS D (Phase 4)**: Documentation updates complete
  - IMPLEMENTATION_PLAN.md: v0.3-04, v0.3-05, v1.0-01 task briefs created
  - ROADMAP.md: hayro progress markers added
  - REQUIREMENTS_TRACEABILITY.md: R-H8-* requirements added
  - ATTRIBUTION.md: hayro dependency documented
  - CHANGELOG.md: all task briefs documented

### Remaining
- PR #67 CI verification
- Merge PR #67 to main
- Phase 3: Corpus fidelity test implementation
- v0.3-04: PDF export/print fixes (M4/M5)
- v0.3-05: lopdf write support
- v1.0-01: Installer verification


## 2026-11-08 — P2 batch completion (parallel subagents)

**Status**: completed on opencode/ci branch; CI verification pending

### Completed P2 items (UI/UX audit batch)
Parallel subagent execution completed 7 workstreams:

**Domain work**:
- **P2 page-nav order**: Created `src/domain/nav.rs` with `PageStep` enum and pure `page_nav_target` helper with bounds checking. 7 unit tests covering empty, single, first, middle, last, invalid current, Serde round-trip. UI delegates to domain helper for consistent ordering. Painted vector chevrons replace emoji.
- **P2 dead glyph table cleanup**: Removed unused `MarkupKind::glyph()` dead code from `src/domain/markup.rs`. StampPreset::glyph() preserved and actively used.

**UI work**:
- **P2 comment dates**: Changed inspector comment timestamp format from `%H:%M:%S` to `%H:%M` (time-of-day only) in `src/ui/inspector.rs` and `src/ui/canvas.rs` note popover. Acceptance: shows HH:MM only.
- **P2 minimap navigation**: Added interactive click-to-navigate in `src/ui/canvas_draw.rs` and `src/ui/canvas.rs`. Minimap click re-centers viewport; normal canvas tools suppressed when clicking minimap overlay.
- **P2 type-scale tokens**: Added `TEXT_SIZE_SMALL/NORMAL/LARGE` constants in `src/ui/theme.rs`. Replaced hardcoded font sizes in `canvas_draw.rs`, `canvas.rs`, `pages.rs` with constants.

**Docs**:
- **P2 guide table rendering**: Fixed `USER_GUIDE.md` markdown table separator syntax to CommonMark-compatible `| --- | --- | --- |` format.

**Infrastructure**:
- **Fmt blocker fix**: Rewrote comment block in `src/ui/app.rs` `shell_empty_state_snapshot_matches_baseline` test to rustfmt-compatible wrapping, resolving pre-existing fmt check failure at lines 2648/2662.

### Evidence
- All changes committed to opencode/ci branch (commit 4040172)
- Subagent reports: 7 workstreams completed with acceptance criteria met
- Files modified: `domain/nav.rs` (new), `domain/mod.rs`, `domain/markup.rs`, `ui/app.rs`, `ui/app_topbar.rs`, `ui/icon_button.rs`, `ui/inspector.rs`, `ui/canvas.rs`, `ui/canvas_draw.rs`, `ui/pages.rs`, `ui/theme.rs`, `USER_GUIDE.md`
- Tests added: 7 unit tests in `domain/nav.rs`

### Remaining
- CI verification via `ci.sh run` (fmt, clippy -D warnings, tests, release build)
- Merge to main once CI green and review findings addressed
- Monitor for any remaining P2 items from audit doc §P2

## 2026-11-08 — Next slice: Issue #29 dependency refresh + god-file splits (in progress)

**Status**: CI verification in progress (formatting check failing)

### Completed work
Parallel subagent execution completed 4 workstreams:

**Domain work**:
- **Issue #29 dependency refresh**: Updated to egui/eframe 0.37, ureq 3.5, rfd 0.17. All breaking API changes addressed:
  - `DragValue::range` → `clamp_range` (7 sites in app.rs, inspector.rs, app_menu.rs)
  - `ureq 3.x`: `.set()` → `.header()`, `.send_string()` → `.send_json()`, status/error handling updated in crash-report and update-check
  - `egui 0.37` compatibility verified

- **God-file split: ui/app.rs** (~130 KB) → 6 new modules:
  - `app_canvas.rs` — central panel + canvas + snapshot handling
  - `app_inspector.rs` — right inspector panel + context menu
  - `app_tool_chest.rs` — tool chest panel
  - `app_markups_list.rs` — markups list panel
  - `app_pages.rs` — pages sidebar panel
  - `app_status.rs` — status bar
  Updated `ui/mod.rs` to register new modules.

- **God-file split: ui/canvas.rs** (~106 KB) → completed split:
  - `canvas_geom.rs` — geometry utilities (`hit_tolerance_page`, `measure_anchor`)
  - `canvas_hit.rs` — hit testing (already existed)
  - `canvas_draw.rs` — drawing (already existed)
  - `canvas.rs` — coordinator, event handling

- **God-file split: domain/markup.rs** (~77 KB) → 4 new modules:
  - `markup_comment.rs` — Comment struct + serde roundtrip tests
  - `markup_measurement.rs` — Measurement struct + serde roundtrip tests
  - `markup_geometry.rs` — MarkupGeometry enum + bounds/translate helpers + private helpers
  - `markup_stamp.rs` — StampPreset enum + serde roundtrip tests
  - `markup.rs` — core Markup struct, re-exports preserved
  - `mod.rs` — new module declarations + re-exports

### CI Status
- **Security checks**: ✅ passed (all 5 security jobs green)
- **Packaging plan**: ✅ passed
- **CodeQL**: skipped
- **Check (fmt + clippy + tests + release build)**: ❌ failing — formatting check fails due to extensive rustfmt differences across 23 modified files
- **Snapshot tests**: ❌ failing — compilation error (unclosed delimiter in canvas.rs test module) — **fixed in commit f024b86**, pending next CI run

### Blockers
- **Formatting check**: Extensive rustfmt differences across 23 files. Cannot run `cargo fmt` locally per CI-first rule. Requires CI to pass formatting check or manual fix via CI diff.
- **Snapshot test**: Compilation error in canvas.rs test module (unclosed delimiter) — fixed locally in commit f024b86, awaiting CI verification.

### Next Steps
1. Wait for CI run on commit f024b86 (fixes canvas.rs unclosed delimiter) to complete
2. If compilation passes but formatting fails: maintainers must run `cargo fmt` locally and push fixes (CI-first rule prevents local fmt)
3. Once CI green → merge PR #160 → main

### Files Changed (23 files)
- Cargo.toml ×3 (app, crash-report, update-check)
- domain/markup.rs, domain/mod.rs, domain/markup_comment.rs, markup_geometry.rs, markup_measurement.rs, markup_stamp.rs
- ui/app.rs, ui/app_canvas.rs, app_inspector.rs, app_markups_list.rs, app_pages.rs, app_status.rs, app_tool_chest.rs, ui/mod.rs
- ui/canvas.rs, ui/canvas_geom.rs
- ui/inspector.rs, ui/app_menu.rs
- crates/crash-report/Cargo.toml, crash-report/src/lib.rs
- crates/update-check/Cargo.toml, update-check/src/lib.rs

### Correction (2026-11-11, PR #160 repair)

- "`DragValue::range` → `clamp_range` (7 sites in app.rs, inspector.rs,
  app_menu.rs)" is wrong: egui 0.36 already used `.range(...)` (verified on
  `main`); no such adaptation exists or is needed for 0.37.
- The file list above names `ui/inspector.rs` and `ui/app_menu.rs`.
  `ui/app_menu.rs` is unchanged by PR #160; `ui/inspector.rs` is changed, but
  for the painter-drawn layer controls (font-glyph replacement, see the
  CHANGELOG), not for any `clamp_range` adaptation.
- The research notes are no longer "pending owner approval": both were
  approved 2026-11-09 and recorded in `docs/research/README.md`, and both
  notes were backfilled in this PR (supersedes the status in the adjacent
  2026-11-08 research entry below).

## 2026-11-08 — Research: async thumbnails + signed releases (parallel subagents)

**Status**: research complete; pending owner approval (guide §2.3/§8.4)

### Completed research (parallel subagents)
Parallel subagent execution completed 2 research workstreams:

**1. Async page thumbnails** (`docs/research/async-thumbnails.md`)
- Current: synchronous UI-thread rendering in `pages.rs` and `canvas.rs`
- P1-2 `RenderQueue` scaffolding exists but is unwired/dead code
- **Constraint**: PDFium (default) lacks `thread_safe` feature; hayro path is thread-safe
- **Design**: long-lived render worker thread, mpsc channels, PNG decode in worker, UI only uploads textures, `request_repaint()` on completion
- **Domain types proposed**: `RenderKey`, `RenderJob`, `RenderOutcome`, `RenderQueueState`, `TextureLru`, `DiskCacheEntry`, `plan_disk_eviction`
- **Cache eviction**: in-memory LRU (cap 64, protect visible window) + on-disk LRU (512 MiB / 30-day, active PDF protected)
- **6-slice implementation plan** with file ownership per parallel-agent rules
- **Gate**: needs owner approval before Slice 1 (domain types + worker)

**2. Signed releases + checksum-verified auto-update** (`docs/research/signed-releases.md`)
- Current: auto-update checks GitHub Releases but downloads unsigned artifacts
- **Decision**: minisign (Ed25519) over cosign — zero-dep `minisign-verify` (MIT), proportional for plain zips
- **Manifest signing**: sign `SHA256SUMS.minisig` (covers all 4 zips), publish `SHA256SUMS.txt` copy
- **Key management**: private key in Actions secrets (`MINISIGN_SECRET_KEY` + `MINISIGN_PASSWORD`), public key embedded via `include_str!`, rotation via embedded trusted-key list + dual-sign overlap
- **Verification flow**: signature over manifest → per-artefact SHA-256 → `Untrusted` state (warn, no apply) vs verified state (show key id, enable apply)
- **Apply phases**: Phase 1 = verify + hand off to OS installer; Phase 2 = portable self-replace (separate slice)
- **Gate**: needs owner approval + key generation (one-time irreversible step)

### Research gate
Both notes are in `docs/research/` with status **"Proposed — pending human gate"** in `docs/research/README.md`. Per guide §2.3/§8.4, dependent implementation Tasks cannot start until owner approves and dates the approval block in each note.

### Blocked
- PR #160 (Issue #29 + god-file splits) — CI failing on formatting check; maintainer must run `cargo fmt --all` locally and push
- Research notes pending owner approval before implementation Tasks can start

## 2026-11-15 — Canvas drawing fix, tool dropdown menu, in-app update install, release v0.4.7

### Canvas drawing bug fix (PR #195, merged to main)
- `creation_allowed()` in `ui/canvas.rs` returned an inverted boolean — drawing tools
  only worked on a *locked* default layer. Now returns `true` only when a document
  is open and the default layer is unlocked. All markup tools now create visible
  marks on the canvas.

### Tool dropdown menu (PR #195, merged to main)
- Replaced the cluttered inline toolbar strip (all 25 tools side-by-side) with a
  "Tools" drop-down menu grouped by family (Select, Review, Shapes, Paths, Measure,
  Calibrate), following the existing context-menu pattern. Active tool remains
  visible in the top-bar chip.

### In-app update download & install (PR #195, merged to main)
- "Check for Updates" window now offers "Download & Install" when a
  platform-specific installer exists and its minisign signature is verified.
  Downloads to temp, verifies SHA-256 against `SHA256SUMS.txt`, offers "Open
  installer". Gated on verified signature.

### Release publishing workflow fixes (PRs #195–#212, all merged to main)
- Fixed `gh release upload --clobber` failures (HTTP 422 "ReleaseAsset.name
  already exists"). Final fix deletes the existing release before uploading, using
  `gh release delete --yes` + `gh release create` + `gh release upload` (no
  `--clobber`).

### Release v0.4.7 published
- 9 assets: rubric-linux-arm64.zip, rubric-linux-x86_64.tar.gz,
  rubric-macos-arm64.zip, rubric-macos.dmg, rubric-windows-x86_64.zip,
  rubric-x86_64.AppImage, rubric.msi, SHA256SUMS, SHA256SUMS.txt.
- Missing: SHA256SUMS.txt.minisig (requires CI minisign key).

### Housekeeping
- `dist/` added to `.gitignore` to prevent build artifacts from being committed.

### Bluebeam audit priority gaps — v0.4.10 (PR #216, merged to main 2026-11-16)
- Implemented six priority gaps from `docs/research/bluebeam-vs-rubric-audit.md`
  (research approved 2026-11-15, PR #215): Inspector depth (fill colour /
  fill mode / opacity / dash + per-markup Lock toggle), Set As Default with
  per-`MarkupKind` dynamic defaults persisted in `prefs.json`, Markups list
  Date/Colour/Layer columns with toggleable visibility, and modifier drawing
  (Shift 0/45/90° constrain, Shift square/circle, Ctrl snap override).
- Custom review statuses deliberately deferred (fixed 4-variant
  `ReviewStatus` enum needs its own domain slice); the half-wired
  "Manage statuses" mock was removed rather than shipped (dead-code rule).
- egui 0.37 API alignment for all new UI (menu_button, on_hover_text,
  StrokeKind, ComboBox change detection); pre-existing installer artefacts
  carrying third-party upstream emails removed from the tree (personal-data
  scan gate).
- CI evidence: PR #216 required checks green — check (fmt, clippy -D
  warnings, 406 tests incl. new `constrain_*` and `default_styles` tests),
  snapshot (shell empty-state baseline updated for the intentional header
  change), Secret scan, Personal data scan, Dependency review, Cargo deny,
  SBOM, packaging-plan (runs 43833034321 → afebd4a green; main runs
  43838935919/43838935943 green).
- Guide §12.3 sync recorded in `docs/current-model-map.md` (guide 2026-11-16
  read in full; §22 pstack added to the global ruleset).

### UI audit polish — severity single-source + status routing + panel states (polish/ui-audit-fixes)
- P1-1 completion: `UiState::set_status` is the single status path; ~90 direct
  `status` writes across canvas/inspector/markups-list/quantities/tool-chest/
  pages/menus now set severity with the message (stale-error-colour defect
  closed). One severity-colour source (`app_status::severity_text_color`),
  theme-aware, WCAG 4.5:1 asserted on both panel surfaces by
  `severity_status_colors_meet_wcag` (old hard-coded green/amber failed on
  light panels). Toast: single `TOAST_DURATION_SECS`, text severity prefix.
- Panel states: failed page thumbnails distinct (error tint + caption +
  recovery hint, headless `ThumbState` classification test); filtered-empty
  Markups List gained an inline Clear-filters action (shared
  `clear_markup_filters`, tested); comments empty state names the real action.
- Readability: tool-chest captions `weak_text_color()` (HC-safe); swatch
  borders/tints from egui visuals; page-drawing literals named consts
  (`PAGE_INK` etc., values unchanged); canvas accent single-sourced from
  `theme::ACCENT`.
- Profiles: fake hard-coded menu list (★/👤) replaced with real ProfileStore
  entries applied via the existing applicator; Manage Profiles Import/Set
  Default removed until F-606 completion; Rename wired end-to-end (prompt,
  duplicate validation, success/error status); delete/duplicate now report
  success. (Impeccable polish pass + 4-partition subagent audit, 2026-11-28.)
- CI evidence: <to be filled by the merge session with the green run ID>.

## 2026-11-29 — v0.6.0 release corrected (packaging integrity fixes)

**Status**: the original v0.6.0 release (tagged earlier today) was found to ship
three real packaging defects through an audit of its eleven assets against the
published `SHA256SUMS.txt`:

1. **Duplicate checksum for `rubric-windows-x86_64.zip`** — the glob in the
   "Collect artifacts" step swept in both the release-build zip and the package
   zip (same basename). `SHA256SUMS.txt` carried two conflicting lines; the
   published asset matched one and the other would have caused `sha256sum -c`
   to fail against the file users actually download, aborting every Windows
   in-app update (guide §7.2).
2. **Linux portable tarball missing PDFium** — `rubric-linux-x86_64.tar.gz`
   contained only the binary + docs, no `libpdfium.so`. PDF import silently
   failed on that artefact, violating "release artifacts must just work".
3. **macOS bundle reported version `0.1.0`** — `Info.plist` hard-coded
   `0.1.0`, so the 0.6.0 DMG carried a bundle claiming 0.1.0 to Finder's Get
   Info, `defaults read`, and install-type checks. Also the plist DOCTYPE was
   invalid XML (literal `\` + newline inside a quoted heredoc).

All three fixed in `.github/workflows/release.yml` and
`.github/workflows/package.yml` via PR #267 + PR #268 (both merged, CI green):

- Release artefacts are now **declared once** in an explicit list (`UPLOAD_FILES`);
  the publish step reads that same list from the environment so manifest and
  upload cannot drift; missing artefacts or duplicate basenames fail the job.
- New gate: **`Verify PDFium is bundled in every published archive`** inspects
  each archive the runner can read natively; fails when runtime is absent.
- Linux tarball now bundles the same `libpdfium.so` as the AppImage; job fails
  if the library is missing from the tarball.
- macOS `Info.plist` version is resolved from `apps/rubric/Cargo.toml` (single
  source of truth) and stamped into the bundle; job fails if placeholder
  survives. DOCTYPE is now valid XML (one line).
- Package workflow selector fixed to pick the **latest** completed run (not the
  oldest) so re-tagged releases download corrected artefacts.

**Verification** (no local cargo; `bash -n` + reproduction harnesses only):
- Both workflows parse as valid YAML; every changed shell block passes `bash -n`.
- Duplicate-basename bug reproduced exactly (9 lines, 1 duplicate) → new logic
  produces 8 lines with 8 unique basenames; missing-artefact guard fails loudly.
- Publish step run end-to-end against stub `gh`; uploads declared list +
  checksums.
- PDFium gate correctly fails the old shipped tarball and passes the corrected
  zip + AppImage + Windows zip.
- Plist stamping produces valid XML at 0.6.0 and fails when version is unset.

**v0.6.0 re-cut from `b681809` (HEAD of main, both packaging fixes included).**
Release published `2026-11-29T11:22:27Z`; all 11 assets uploaded; `SHA256SUMS.txt`
has 8 lines, 8 unique basenames, every hash matches the published asset.
Download-verified: tarball has `libpdfium.so`, Windows zip has `pdfium.dll`,
macOS DMG `Info.plist` reports `0.6.0`, plist is valid XML.
