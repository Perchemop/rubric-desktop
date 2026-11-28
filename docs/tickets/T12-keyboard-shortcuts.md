# T12: Fix Keyboard Shortcuts dialog + USER_GUIDE.md (P1-12)

**Epic:** UI-AUDIT  
**Type:** Fix  
**Status:** Ready

## Description
The Keyboard Shortcuts dialog advertises shortcuts that don't exist and omits
shortcuts that do:

**False claims (remove):**
- "Ctrl+N — New Project" — no such handler
- "Full Screen (Esc)" — no Esc-fullscreen handler

**Missing shortcuts (add):**
- Ctrl+I — Import PDF
- Ctrl+P — Print page
- Tab — focus navigation (default egui)
- Zoom presets: Ctrl++ / Ctrl+- / Ctrl+0
- Page navigation: PageUp / PageDown

USER_GUIDE.md repeats the same two false claims and needs the same corrections.

## Acceptance Criteria
```
Given the Keyboard Shortcuts dialog is open
Then it lists only real shortcuts (no Ctrl+N, no Esc-fullscreen)
And it lists Ctrl+I, Ctrl+P, Ctrl++/Ctrl+-/Ctrl+0, PageUp/PageDown, Tab
```

```
Given USER_GUIDE.md is read
Then it does not claim Ctrl+N or Esc-fullscreen exist
```

## Implementation Steps
1. [ ] Edit `draw_keyboard_shortcuts()` in `app_dialogs.rs`:
   - Remove "Ctrl+N — New Project"
   - Remove "Full Screen (Esc)"
   - Add "Ctrl+I — Import PDF"
   - Add "Ctrl+P — Print Page"
   - Add zoom presets line
   - Add PageUp/PageDown line
   - Add Tab line
2. [ ] Edit `USER_GUIDE.md` to remove false claims
3. [ ] No new test needed (dialog content is not directly testable)

## Files to Modify
- `apps/rubric/src/ui/app_dialogs.rs` - `draw_keyboard_shortcuts()`
- `USER_GUIDE.md` - fix false claims

## Dependencies
- None

## Risks
- Low — dialog text only, no behaviour change