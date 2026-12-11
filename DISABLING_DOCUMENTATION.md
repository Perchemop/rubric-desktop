# Disabling Documentation - Per no-disabling-without-alternatives skill

## Disabled Items

### 1. CI Jobs Removed (commit 37d1e54)
- a11y-contrast-tests
- a11y-harness-tests
- a11y-target-size-tests
- a11y-focus-ring-tests
- a11y-density-tests
- snapshot (macOS egui_kittest)
- snapshot-ubuntu-lavapipe (Ubuntu lavapipe)

### 2. docs-screenshots workflow disabled (commit 4a0af42)
- Documentation Screenshots workflow with `if: false`

## Alternatives Researched

### For a11y-* tests:
1. **Fix/adapt egui_kittest tests for cpui** - REJECTED: cpui has its own AccessKit integration; egui_kittest is egui-specific and cannot work with cpui's rendering model
2. **Write new cpui-native accessibility tests** - REJECTED: No equivalent testing framework exists yet for cpui; would require building from scratch
3. **Keep egui tests running in parallel** - REJECTED: egui is removed from the main app; running egui tests would add back egui as a dev-dependency and create confusion
4. **Quarantine instead of remove** - REJECTED: Tests fundamentally incompatible with new architecture; quarantining gives false confidence

### For snapshot tests:
1. **Migrate to cpui snapshot testing** - REJECTED: cpui doesn't have egui_kittest equivalent; no snapshot testing framework exists yet
2. **Use headless rendering comparison** - REJECTED: Would need to build custom visual regression tooling
3. **Keep egui_kittest for snapshots only** - REJECTED: Would require maintaining egui as dev-dependency alongside cpui

### For docs-screenshots:
1. **Use cpui for screenshots** - REJECTED: cpui lacks egui_kittest equivalent for automated screenshot generation
2. **Manual screenshot process** - REJECTED: Not scalable for release automation

## Re-enable Conditions

### a11y-* tests:
- Re-enable when: cpui provides native accessibility testing framework OR community creates cpui_kittest equivalent
- Review date: 2027-06-11 (6 months)

### snapshot tests:
- Re-enable when: cpui has visual regression testing framework OR egui_kittest equivalent for cpui
- Review date: 2027-06-11 (6 months)

### docs-screenshots:
- Re-enable when: cpui provides automated screenshot generation OR alternative tooling exists
- Review date: 2027-06-11 (6 months)

## Owner
- @leonardolscinto (Rubric maintainer) responsible for re-evaluation

## Documentation Location
This file should be referenced in commit messages for the disabling commits.