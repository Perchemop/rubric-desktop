# Development — Workflow and Conventions

## Constraints (facts)

- The local machine is memory-constrained; **all heavy work runs in GitHub
  Actions** (user directive 2026-10-19, AGENTS.md "CI-first").
- The repository is public with unlimited CI minutes.
- Subagents run on free OpenCode model tiers only.

## Local vs CI

**No `cargo` command runs on this machine — ever** (user directive
2026-10-24, superseding the earlier "fmt locally is fine" exception). Format
check, clippy, tests, and builds are all CI-only. When CI reports a fmt or
clippy failure, fix the source by hand and push again.

| Task | Where |
|---|---|
| Editing, reading, docs | Local |
| Read-only `git status/diff`, `gh run view` | Local |
| `cargo fmt --check`, `clippy`, `test`, release build | **CI only** — never locally |

## Task workflow (guide §5, §8)

Every change is a **Task** in the CTO.new-style cycle
`Chat (plan) → Task (execute) → Pull Request (review) → Merge`:

1. **Chat / plan** — pick the next unfinished slice (`PROGRESS.md`,
   `ROADMAP.md`) and write a Task brief (requirement IDs, files
   likely touched, acceptance criteria, definition of done).
2. **Task / execute** — implement via the subagent pipeline in
   `.opencode/agents/`: `coder` plus the stage specialists it needs
   (`domain-dev` → `test-writer` → `ui-dev` → `docs-writer`), with `fixer`
   handling fmt/clippy/test failures. Subagents never commit or push; the parent
   agent does.
3. Commit a small focused Task, push, and open/update a
   **Pull Request** (the CI runner drives this).
4. **Review** — GitHub Actions (the free Task Runner) runs fmt → clippy
   `-D warnings` → `cargo test --all` → release build; the `reviewer` subagent
   and the human review the PR. Route failures to `fixer`.
5. **Merge** — the **agent merges** once CI is green and review findings are
   addressed (owner directive 2026-10-26); the owner may ask to review a PR
   first, in which case the agent holds. Record exact results in
   `PROGRESS.md` / `CHANGELOG.md`; update
   `ROADMAP.md`. Never claim a feature is
   done before CI is green.

## Definition of Done (per Task)

See guide §8 and `docs/qc/checklist.md`: requirements implemented, tests
covering normal + failure paths, CI green, **Pull Request opened/updated for
review** (using `.github/PULL_REQUEST_TEMPLATE.md`), ROADMAP/CHANGELOG/parity
updated when a tracked item completes, no fake success states, change small and
reviewable, and no heavy work run locally.

## Testing

- Unit tests live beside the code in `src/domain/*` and `src/data/*`;
  integration tests in `tests/domain_tests.rs`.
- Headless tests must not require a display.
- PDF-rendering tests hard-assert when `RUBRIC_PDFIUM_PATH` is set (CI sets
  it after fetching PDFium) and skip gracefully when unset locally.

## Environment variables

- `RUBRIC_PDFIUM_PATH` — directory (or file) of the PDFium shared library
  for `data::pdf` (CI sets `/home/runner/pdfium/lib`).

## Originality

Rubric's code, docs and assets are original work, derived from public
standards and capability-level
inspiration (`docs/inspiration.md`). Third-party dependencies are
permissively licensed and listed in `ATTRIBUTION.md`.

## Branch protection and settings

# Development and branch-protection settings

Recorded 2026-11-18 (guide §9.3, II.26.7).

## Branch protection on `main`

The default branch is protected. Changes land only through a reviewed pull
request merge; direct pushes to `main` are disabled. Settings in force:

- Require a pull request before merging.
- Require status checks to pass. The authoritative checks are the exact names
  in `.ci-required.txt`:
  - `check`
  - `snapshot`
  - `Secret scan`
  - `Personal data scan`
  - `Dependency review`
  - `Cargo deny (licences, advisories)`
  - `SBOM (SPDX + CycloneDX)`
  - `packaging-plan`
- Require linear history.
- Do not allow force-pushes.
- Do not allow deletions.
- `enforce_admins: true` — no admin bypass.
- Require conversation resolution before merging.

`CodeQL (SAST)` is deliberately not an authoritative PR check: it is skipped on
pull requests (it runs on pushes to `main` and on a schedule), so it is reported
but does not decide the PR verdict. Other checks not listed in
`.ci-required.txt` are likewise reported without blocking.

These settings are recorded from the repository's own rules (`.ci-required.txt`,
`AGENTS.md`, guide §9.3); the live GitHub configuration is the owner's
responsibility to confirm.

## Dev identity

Every git action — commit, PR, merge, tag — is authored as
`Rubric Dev <dev@example.com>` (repository-local git config, asserted by
`ci.sh`). The GitHub login of the Dev account is `Perchemop`, owner of the
project remote `https://github.com/Perchemop/rubric-desktop.git`. GitHub
attributes the push/merge event visually to the account holding the credential;
that is a platform limitation recorded in guide II.26.7, not a reason to use a
personal identity in commit metadata.

## Enforcing tool

`~/.config/opencode/scripts/ci.sh` is the enforcing tool and the only supported
path to `main`: it asserts the Dev identity (name, email, and `gh api user`
login), commits the working tree to a branch, pushes it, opens or updates the
pull request, waits for the required checks, and reports the CI verdict. An
identity mismatch or a red authoritative check blocks the merge. No agent
pushes or merges by hand.

### Release-note screenshots

Standing requirement: every new user-visible feature ships with release-note
screenshots. The agreed mechanism:

- Each feature slice adds one `#[ignore]`d kittest capture test that drives
  the feature's UI end to end, reusing the existing `app.rs` fixture helpers
  to build the app state, and saves the captured frame as a PNG.
- The tests stay `#[ignore]`d so normal `cargo test` runs (and CI) stay fast;
  they are run by hand at release time, not in every CI pass.
- At release, the release agent runs the capture tests, and attaches the PNGs
  as release assets on the GitHub release.
- The release body embeds the images (markdown `![](asset-name.png)` relative
  references), edited in with `gh release edit` after the auto-generated body
  is written.
