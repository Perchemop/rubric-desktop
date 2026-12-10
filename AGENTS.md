# AGENTS.md

This document provides guidance for AI coding agents working on **Rubric**.

## Purpose
Build a free, cross-platform Rust PDF markup/measurement desktop app (egui/eframe). Adhere to the build guide `~/guide.md` (kept outside the repo, never committed/pushed) — the **single source of truth**, targeting the **DeepSeek Harness (DSH)** runtime (guide Authority preamble, §5.6). The former `~/addendum.md` companion is retired and no longer present; where the guide references addendum sections, the guide's own inline fallbacks are binding (§15 session prompt, §17 Rust rules). Agents never edit the guide — changes go through the human-owned maintenance repository (guide §18). Other products may be named only as capability-level inspiration in `docs/inspiration.md`. Maintain quality gates.

## Operating model (CTO.new-style free process, guide §5)

Every unit of work follows one cycle, emulating cto.new but entirely on free
models and GitHub Actions:

    Chat (plan)  →  Task (execute)  →  Pull Request (review)  →  Merge

- **Chat (planning)** — `orchestrator` clarifies the goal, writes a Task brief
  (requirement IDs, files likely touched, acceptance criteria, definition of
  done) and updates `IMPLEMENTATION_PLAN.md`. It never edits application code
  and never runs heavy builds.
- **Task (execution)** — `coder` (with the stage specialists it needs) makes one
  small, bounded vertical slice, updates tests and tracking files, then commits
  and pushes. GitHub Actions is the free **Task Runner** that verifies it.
- **Pull Request (review)** — the change lands as a PR; the CI run plus the
  `reviewer` subagent and the human review it (trust but verify; Reviewer role
  guide §5.3, QC gates guide §9).
- **Merge** — the **agent merges** once CI is green and review findings are
  addressed (owner directive 2026-10-26). The owner may still ask to review a
  PR first; otherwise do not wait for a manual merge.
- **PR template** — every PR uses `.github/PULL_REQUEST_TEMPLATE.md` (acceptance criteria, tests, CI, no proprietary material); reviewers reject PRs that fail its checklist (guide §8.3).
- **Roadmap** — `ROADMAP.md` tracks staged milestones and readiness %; percentages move **only from verified evidence** (guide §6.3 readiness definitions).
- **Research gate** — public research lives in `docs/research/*.md` as original summaries + URLs, and needs explicit human approval before dependent implementation Tasks (guide §2.3, §8.4).

## Codebase rules
- Rust only, 100% free OSS.
- Domain-first: `src/domain/` is pure (no UI), fully serialisable with serde, testable headlessly.
- Formatting: rustfmt conventions, checked by CI. No trailing whitespace.
- Linting: `cargo clippy -- -D warnings` (treat warnings as errors).
- Testing: `cargo test` is the QA engine, run **by CI, never locally** (see CI-first below). Add/extend tests when changing behaviour or fixing bugs.
- Error handling: use `thiserror` for domain/data errors; avoid panics in logic; prefer `Result`.
- Conventions: snake_case, modules flat and explicit; doc comments for public API.
- Dependencies: prefer well-maintained, MIT/Apache-2.0 crates.
- UI: egui/eframe; viewport with app icon; responsive panels; keyboard shortcuts (Ctrl+S save, Ctrl+Z undo, Ctrl+Y redo, Esc/Del).
- Persistence: JSON (serde_json), `.rubric.json` extension, human-readable; include UUIDs and timestamps.
- Git: fresh repo, never commit external reference material; commit small, focused slices; messages imperative and descriptive.

## Git identity (guide II.26.7, re-homed here 2026-10-30)

Every git action — commit, PR, merge, tag — is authored as the app's dev
identity: `Rubric Dev <dev@example.com>` (repository-local config; the same
rule `ci.sh` asserts). This keeps human and agent contributions
distinguishable and avoids publishing a real person's name or address. GitHub
PR/merge **authorship** follows the pushing account, which is a platform
limitation, not a licence to use a personal identity in commit metadata. See
`GOVERNANCE.md` and `docs/guide-compliance.md` (gap G6).

## Testing strategy
- Unit tests in `src/domain/*` modules and `tests/domain_tests.rs`.
- Headless tests must not require a display. UI is integration surface; logic lives in domain.
- Roundtrip tests: serialise → deserialise and assert equality.

## Implementation guidance
- Build in vertical slices; update PROGRESS.md, CHANGELOG.md, DECISIONS.md, REQUIREMENTS_TRACEABILITY.md as you go.
- When adding features: define domain types first, add tests, then UI.
- Measurements: recompute on geometry change using page scale; store `value_points` to enable rescaling.
- Hit testing: use tolerance; prefer segment/bounds hit tests per geometry.
- Undo/redo: project snapshots in `History` (bounded to 128). Push snapshot on destructive/committed actions; avoid spamming during live drags.

## Parallelisation (owner directive 2026-10-31)

Speed up **multi-part** work (audit fixes, refactors, broad cleanups) by spawning
**several subagents at once**, one per independent workstream, rather than doing
everything serially. Partition by **file** so concurrent edits never collide
(e.g. one agent owns `ui/canvas.rs`, another `ui/inspector.rs`, another
`ui/markups_list.rs`+`ui/toolbar.rs`, another the domain tests). Each subagent is
read/write on its own files, returns a concise report of what it changed, and
**never commits or pushes** — the parent integrates all workstreams into one
commit/PR and lets CI verify. Where file sets must overlap, use separate git
worktrees instead of a shared tree. "Remember this" — keep parallelising by
default for broad work.

## Subagent pipeline
Specialised subagents live in `.opencode/agents/` (legacy directory name; the
guide's canonical layout is `.dsh/agents/`, guide §5.3): `orchestrator`
(Chat/planning) and `coder` (Task execution) are the process roles; the build is
split by stage into `domain-dev` (types + unit tests) → `test-writer`
(coverage) → `ui-dev` (egui slices) → `reviewer` (read-only review) →
`docs-writer` (process docs) → `fixer` (fmt/clippy/check failures), with
`ci-runner` driving the GitHub Actions Task Runner. These names are
**specialisations of the guide §5.3 canonical roles** (Orchestrator, Coder,
Explorer/Researcher, Reviewer, Designer) as permitted by guide §5.7.3:
`domain-dev`/`test-writer`/`ui-dev`/`fixer`/`docs-writer` are Coder
specialisations; `ci-runner` is the Coder verification step (guide §5.6.4).
All run on DSH free models (NVIDIA free fallback, guide §5.2) in `subagent`
mode. Conventions: subagents never commit or push — the parent agent does, and
it opens the Pull Request.

## Suite infrastructure (guide §7)
`crates/crash-report` and `crates/update-check` are shared crates consumed by
the app; a future suite app reuses them rather than reinventing crash/update
behaviour.

- **crash-report**: installs the panic hook, captures app version / OS /
  scrubbed backtrace, shows a review-and-cancel dialog, then either creates a
  GitHub issue with a **user-supplied** token or opens a pre-filled New Issue
  URL. A privileged bot token must never be embedded in the client.
- **update-check**: queries the GitHub Releases API, compares against the
  running version, fails soft offline, and caches briefly (no API abuse).

## CI-first (no heavy local runs)
**No cargo command is ever run on the local machine — not even `cargo fmt`,
`cargo check`, or a "small" test.** All Rust toolchain work (format check,
lint, tests, builds, packaging) runs in **GitHub Actions** — the free cloud
Task Runner. The desktop host is memory-constrained and must never execute the
toolchain. Formatting problems reported by CI are fixed by editing files by
hand and re-running CI.

Workflow: edit → commit → push → open/update a **Pull Request** → read the CI
run (`gh run view <id>`) → fix failures by editing the source → push again.
The agent merges the Pull Request once CI is green and review findings are
addressed (owner directive 2026-10-26). Every PR runs fmt check,
clippy (`-D warnings`), full tests, and a release build.

## Local machine (hard rule)

- Read-only git, file editing, `gh`, and reading CI logs are the only local
  activities.
- **Never run any `cargo` command locally** (no fmt/check/test/build/clippy),
  and never launch the GUI here as part of "testing" more than a quick
  user-driven check the human asks for.
- If CI reports a formatting or lint failure, fix it by editing the source and
  pushing again — CI is both the checker and the fixer of record.

## Do not
- Commit external reference material or notes about other products;
  capability-level inspiration belongs only in `docs/inspiration.md`.
- Add anything that is not original work. All code, docs and assets must be
  original (public standards + our own spec + capability-level inspiration
  only).
- Introduce AGPL/GPL dependencies without approval.
- Mix UI and business logic.
- Push without running quality gates.
- Leave a green, review-clean PR unmerged unless the owner asked to review it
  first (owner directive 2026-10-26: agents merge completed PRs).

## Release artifacts must "just work" (2026-11-14 owner directive)

**Every released binary must be self-contained and functional out of the box.**

- No required runtime dependencies that the user must manually install.
- PDF import (a core feature) must work without user action — the PDFium
  shared library must be bundled in **all** release artefacts (plain zips
  and package-workflow installers alike).
- The packaging workflow must fail if PDFium is absent from any artefact.
- This applies to all platforms: Linux (x86_64 + aarch64), macOS (arm64),
  Windows (x86_64). Where PDFium binaries don't exist for a platform,
  the build must either:
  a) produce a `--features hayro` pure-Rust variant for that platform, or
  b) be explicitly documented as unsupported in the release notes.
- The release checklist in `.github/workflows/release.yml` and
  `.github/workflows/package.yml` must enforce this.
- `docs/pdfium.md` and `README.md` must reflect the actual bundling
  behaviour (no "user must provide PDFium" for release downloads).

## Completion mandate (mandatory)

Every agent in this repository works **each slice and each step through to
overall completion of the application**, not to a convenient stopping point.

- The queue is the repository's own records: `ROADMAP.md`,
  `IMPLEMENTATION_PLAN.md`, `PROGRESS.md`, `REQUIREMENTS_TRACEABILITY.md`. If an
  in-scope item is unfinished, the work is unfinished.
- Do not pause between slices to ask whether to continue. Continue.
- Never present a summary as though the work were finished while items remain.
- The application is complete only when the quality gates pass (guide §9,
  the §2.5 per-release legal checklist, and CI green on the default branch).

## Recommended Agent Skills

Load these Hermes skills autonomously when their triggers match:

| Skill | Trigger |
|---|---|
| `ci-verified-development` | cargo blocked locally — verify via `ci.sh` only, never run cargo locally |
| `surgical-patch` | Bug fix, small behavior change — narrowest layer, regression proof |
| `systematic-debugging` | Hard bug, performance regression — 4-phase root cause |
| `tdd` / `test-driven-development` | TDD, red-green-refactor, test-first |
| `test-audit` | Audit test suite — find low-value/duplicate tests |
| `review` | Review a diff, branch, or PR |
| `scope-creep-check` | Before opening/merging any PR |
| `verify-and-stop` | Prove work meets acceptance against real artifact |
| `ponytail` | Delete-first minimal-diff coding |
| `principle-fix-root-causes` | Debugging — trace symptom to root cause |
| `principle-prove-it-works` | After completing a task — verify against real artifact |
| `principle-laziness-protocol` | Refactoring — bias toward deletion, smallest change |
| `principle-subtract-before-you-add` | Sequencing — remove dead code first |
| `principle-test-behavior-not-implementation` | Writing tests — assert user-visible behavior |

## Questions and user input — always via the question tool

If you need a decision, clarification, or input from the owner, **present it
with the `question` tool**. Never bury a question in prose, never assume an
answer, and never stall silently.

Ask only when genuinely blocked (an unconfirmed destructive action, two
readings of the requirement that imply different implementations, or a fact
that exists nowhere in the repo or the docs). Offer concrete options with a
recommendation first, then act on the answer and carry on.
