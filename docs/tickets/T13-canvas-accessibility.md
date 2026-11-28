# T13: Canvas + thumbnails accessibility (P1-9)

**Epic:** UI-AUDIT  
**Type:** Fix  
**Status:** Ready

## Description
Canvas and page thumbnails have no AccessKit integration, so screen readers
cannot identify them. There is also no keyboard nudge for moving selected
markups with arrow keys.

## Acceptance Criteria
```
Given the canvas is rendered
Then it has an AccessKit role and label so screen readers can identify it
```

```
Given a markup is selected on the canvas
Then arrow keys nudge the selection by a small increment
```

```
Given a page thumbnail in the sidebar
Then it has an AccessKit label identifying the page number
```

## Implementation Steps
1. [ ] Add `WidgetInfo::labeled()` to the canvas painting area (Role::Image or similar)
2. [ ] Add arrow-key handling in app.rs update loop to nudge selected markup
3. [ ] Add AccessKit labeling to page thumbnails in pages.rs
4. [ ] Add kittest AccessKit assertions for canvas and thumbnails

## Files to Modify
- `apps/rubric/src/ui/canvas.rs` - AccessKit labeling on paint area
- `apps/rubric/src/ui/app.rs` - arrow-key nudge handling
- `apps/rubric/src/ui/pages.rs` - AccessKit labeling on thumbnails
- `apps/rubric/src/ui/app.rs` (kittest) - accessibility assertions

## Dependencies
- None

## Risks
- Medium — AccessKit integration requires careful widget info setup; arrow-key
  nudge must not conflict with existing canvas drag handling