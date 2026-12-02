# Task Brief: Update ROADMAP and Resolve F-606 Contract

## Goal
Update ROADMAP.md to reflect F-607/F-608 implementation completion (merged in PR #277), and resolve the F-606 Profile/Workspace System contract which has infrastructure shipped but contract pending.

## Context
- F-607 Panel Docking & Splitting: **IMPLEMENTED & MERGED** (PR #277)
- F-608 Toolbar Customization: **IMPLEMENTED & MERGED** (PR #277)
- ROADMAP.md still shows F-607/F-608 as "Draft — Pending Review, not shipped" — needs update
- F-606 Profile/Workspace System: infrastructure shipped (PR #264), but contract resolution pending (items 145-148)

## Acceptance Criteria
1. **ROADMAP.md updated**:
   - F-607 section: mark implementation items as done [x], update status to "Shipped v0.6.1"
   - F-608 section: mark implementation items as done [x], update status to "Shipped v0.6.1"
   - F-606 section: resolve contract review conflicts, formally approve

2. **F-606 contract resolution** (items 145-148):
   - [ ] Resolve remaining spec/review conflicts and formally approve the F-606 contract
   - [ ] Replace `docs/user-guide/profiles.md` screenshot placeholders with reviewed evidence
   - [ ] Update ROADMAP F-606 section to reflect contract approval

## Files Likely Touched
- `ROADMAP.md` — primary update
- `docs/spec/profile-workspace-system.spec.md` — if contract conflicts need resolution
- `docs/user-guide/profiles.md` — replace screenshot placeholders
- `CHANGELOG.md` — if F-606 approval warrants entry

## Out of Scope
- F-607/F-608 implementation (already done)
- New feature development
- v1.0.0 multi-platform installer verification (separate slice)

## ROADMAP Link
- F-606 section (lines 120-148)
- F-607 section (lines 150-173) — update to "Shipped"
- F-608 section (lines 175-198) — update to "Shipped"

## Definition of Done
- ROADMAP.md reflects actual implementation state
- F-606 contract formally approved (no "Draft — Pending Review" markers)
- docs/user-guide/profiles.md has real screenshots or reviewed evidence
- CI green on all required checks