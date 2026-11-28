# T11: Restore workspace prefs on startup + expose ui_scale (P1-11)

**Epic:** UI-AUDIT  
**Type:** Fix  
**Status:** Ready

## Description
`show_pages`, `focus_mode`, and `show_minimap` are saved to prefs (via
`build_prefs()` → `save_prefs()`) but never read back on startup. The
`new_headless()` constructor uses `..UiState::default()` for these fields,
so user preferences are lost on restart.

Additionally, `ui_scale` is saved and loaded from prefs and applied via
`egui_ctx.set_pixels_per_point()`, but there is no UI control to change it
(the View menu has zoom but no UI scale).

## Acceptance Criteria
```
Given the user toggles Show Pages / Focus Mode / Show Minimap and restarts
When the app starts again
Then the toggles reflect the user's last choice (not the default)
```

```
Given the View menu is open
Then there is a UI Scale control that changes `egui_ctx.set_pixels_per_point()`
```

## Implementation Steps
1. [ ] In `new_headless()`, read `prefs.show_pages`, `prefs.focus_mode`,
   `prefs.show_minimap` and apply to `UiState` instead of `..default()`
2. [ ] Add a UI Scale slider/input to the View menu in `app_menu.rs`
3. [ ] Add prefs roundtrip test verifying show_pages/focus_mode/show_minimap
   survive save/load
4. [ ] Verify `ui_scale` UI control updates `egui_ctx.set_pixels_per_point()`

## Files to Modify
- `apps/rubric/src/ui/app.rs` - `new_headless()` prefs restoration
- `apps/rubric/src/ui/app_menu.rs` - View menu ui_scale control
- `apps/rubric/src/data/prefs.rs` - prefs roundtrip test (add fields to check)

## Dependencies
- None

## Risks
- Low — reading existing prefs fields that are already saved; no new data