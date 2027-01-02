# Token ledger

This file is the source of truth for token-usage metrics (guide §24.1) and
supersedes `docs/tokens.json` as the ledger. One row per release:

| Column | Meaning |
|---|---|
| Version | Release tag |
| Date | Release date |
| Tokens this release | Metered tokens consumed between this release tag and the previous one |
| Tokens cumulative | Running total from the start of development |
| Notes | Honest context for the numbers |

## Source and measured-only rule

Source: the agent runtime's own per-message usage records
(`~/.jcode/sessions/*.json`, `token_usage` on each assistant message), summed
by `scripts/measure-token-usage.py` over the release-tag window (previous
release publication .. this release publication, project sessions only).
**Measured only:** every number below comes from this project's own runs. Vendor
marketing figures and estimated savings never appear here or in a release note
(guide §19 rule 3).

**Automation (2026-12-15):** `scripts/measure-token-usage.py <version>` prints
`per_release=` and `cumulative=` from the local session store. The NVIDIA
integrate API exposes no usage/metering endpoint (probed 2026-12-15:
`/v1/usage`, `/v1/me/usage`, `/v1/billing`, `/v1/credits` all 404), so the
provider-export path in `scripts/fetch-token-usage.py` cannot return real
numbers; it is retained only as a manual-override hook
(`release_tokens` workflow_dispatch input or `RELEASE_TOKENS` variable).
Releases before v0.8.1 predate local metering, so they stay at honest zero.
The 0.8.2 release window is recorded in
`scripts/measure-token-usage.py` (`RELEASE_WINDOWS["0.8.2"]`,
v0.8.1 publish 2026-12-14T11:55:03Z -> v0.8.2 publish 2026-12-15T10:01:10Z).
The 0.8.3 release window is recorded in
`scripts/measure-token-usage.py` (`RELEASE_WINDOWS["0.8.3"]`,
v0.8.2 publish 2026-12-15T10:01:10Z -> v0.8.3 publish 2026-12-15T12:18:42Z).
The 0.8.4 release window is recorded in
`scripts/measure-token-usage.py` (`RELEASE_WINDOWS["0.8.4"]`,
v0.8.3 publish 2026-12-15T12:18:42Z -> v0.8.4 publish 2026-12-16T10:34:30Z).
The 0.8.5 release window is recorded in
`scripts/measure-token-usage.py` (`RELEASE_WINDOWS["0.8.5"]`,
v0.8.4 publish 2026-12-16T10:34:30Z -> v0.8.5 publish 2026-12-17T10:29:21Z).

## Releases

|| Version | Date | Tokens this release | Tokens cumulative | Notes ||
||---|---|---:|---:|---|
|| v0.3.0 | 2026-11-06 | 0 | 0 | Migrated from `docs/tokens.json`; metering not yet wired -> honest zero |
|| v0.4.10 | 2026-11-16 | 0 | 0 | Migrated from `docs/tokens.json`; metering not yet wired -> honest zero |
|| v0.5.0 | 2026-11-23 | 0 | 0 | Release published; metering not yet wired -> honest zero |
|| v0.5.1 | 2026-11-28 | 0 | 0 | Release published; metering not yet wired -> honest zero |
|| v0.6.0 | 2026-11-29 | 0 | 0 | P1-9->P1-12 audit fixes + F-606 profile infrastructure; metering not yet wired -> honest zero |
|| v0.6.1 | 2026-11-30 | 0 | 0 | Update-download manifest-signature verification (security) + dependency bumps; metering not yet wired -> honest zero |
|| v0.7.0 | 2026-12-04 | 0 | 0 | F-607 Panel Docking & Splitting + F-608 Toolbar Customization + portable self-replace install (Linux); metering not yet wired -> honest zero |
|| v0.8.0 | 2026-12-13 | 0 | 0 | Metering not yet wired -> honest zero |
|| v0.8.1 | 2026-12-14 | 49_203_824 | 49_203_824 | First release with local metering: per-message `token_usage` from the agent runtime's session store (`scripts/measure-token-usage.py 0.8.1`), window v0.8.0->v0.8.1, project sessions (coordinator + swarm worker) |
|| v0.8.2 | 2026-12-15 | 55_684_541 | 106_225_385 | Compare Project dialog (R-V02-02), diff CSV export, inspector a11y labels. Measured via `scripts/measure-token-usage.py 0.8.2`, window v0.8.1->v0.8.2, project sessions (coordinator + hare + vole) |
|| v0.8.3 | 2026-12-15 | 85_364_326 | 201_518_981 | Compare-dialog CSV export button, markups-list export hardening, custom text stamps. Measured via `scripts/measure-token-usage.py 0.8.3`, window v0.8.2->v0.8.3, project sessions (coordinator + dragon + humpback) |
|| v0.8.4 | 2026-12-16 | 303_407_533 | 504_926_514 | Unscaled-page measure prompt, live measure value badge, %DATE% stamp tokens. Measured via `scripts/measure-token-usage.py 0.8.4`, window v0.8.3->v0.8.4, project sessions (coordinator + guppy + nautilus + hatchling) |
|| v0.8.5 | 2026-12-17 | 78_810_796 | 583_737_310 | Shift-ortho + endpoint snapping for measure drafts. Measured via `scripts/measure-token-usage.py 0.8.5`, window v0.8.4->v0.8.5, project sessions (coordinator + calf) |
|| v0.8.6 | 2026-12-19 | 467_067_444 | 1_078_794_163 | egui 0.38 compatibility fixes for snapshot tests and CI; image stamps (gap #12 complete). Measured via `scripts/measure-token-usage.py 0.8.6`, window v0.8.5->v0.8.6, project sessions (coordinator + stallion + poodle + dromedary) |
|| v0.8.7 | 2026-12-20 | 21_895_336 | 1_250_473_905 | Backfill of the published release-notes token block (release published 2026-12-20T01:05:39Z; row added post-hoc from the published body). |
|| v0.8.8 | 2026-12-20 | 62_446_243 | 1_336_629_837 | Multi-select and batch editing (gap #2). Measured via `scripts/measure-token-usage.py 0.8.8`, window v0.8.7 publish->v0.8.8 commit, project sessions (coordinator + hatchling + nautilus + p3 workers). Backfill of the published release-notes token block (release published 2026-12-20T09:29:36Z). |
|| v0.8.9 | 2026-12-21 | 22_691_137 | 1_367_943_334 | PDF summary report (gap #10). Measured via `scripts/measure-token-usage.py 0.8.9`, window v0.8.8 publish 2026-12-20T09:29:36Z -> 2026-12-21T09:40:20Z (excludes release-notes work), project sessions (coordinator + jaguar + lizard + monkey + gorilla). Release published 2026-12-21T10:10:51Z. |
|| v0.8.10 | 2026-12-22 | 198_380_102 | 1_600_381_557 | On-page live legend markup (gap #11). Measured via `scripts/measure-token-usage.py 0.8.10`, window v0.8.9 publish 2026-12-21T10:10:51Z -> 2026-12-22T11:55:08Z, project sessions (coordinator + elephant + rhino + hippo + boar). |
|| v0.8.11 | 2026-12-31 | 546_381_299 | 2_201_656_599 | First-run palette + navigation chrome (gap #15). Measured via `scripts/measure-token-usage.py 0.8.11`, window v0.8.10 publish 2026-12-26T09:07:38Z -> v0.8.11 publish 2026-12-31T01:09:18Z, project sessions (coordinator + train workers). |
|| v0.8.12 | 2027-01-01 | 209_499_400 | 2_413_978_940 | Text search / find bar (gap #9, final slice). Measured via `scripts/measure-token-usage.py 0.8.12`, window v0.8.11 publish 2026-12-31T01:09:18Z -> 2027-01-01T10:55:00Z, project sessions (coordinator + train workers). |
|| v0.8.13 | 2027-01-02 | 58_727_518 | 2_472_706_458 | Design-audit sprint 1: shell subtraction + find-bar centring. Measured via `scripts/measure-token-usage.py 0.8.13`, window v0.8.12 publish 2027-01-01T10:55:00Z -> v0.8.13 publish 2027-01-02T05:36:18Z, project sessions (coordinator + train workers). |
|| v0.8.14 | 2027-01-02 | 169_831_258 | 2_642_537_716 | Design-audit sprint 1 follow-up: six GUI/usability fixes from the post-v0.8.13 audit (#447-#452). Measured via `scripts/measure-token-usage.py 0.8.14`, window v0.8.13 publish 2027-01-02T05:36:18Z -> v0.8.14 publish 2027-01-02T07:42:53Z, project sessions (coordinator + train workers). |

Ledger updated 2026-12-21: v0.8.7/v0.8.8/v0.8.9 rows backfilled from the published release-notes token
blocks; v0.8.9 measured with the standard window rule (previous publish -> measurement, excluding the
release-notes work). Earlier releases predate local
metering and remain honest zeros. No numbers were invented.

## Relationship to `docs/tokens.json`

`docs/tokens.json` is retained in this slice: the in-app release-notes popup and
the release workflow still read it. It remains the build-time bundle until the
guide §24 build script that generates JSON from this table exists. Do not delete
it before that script lands.