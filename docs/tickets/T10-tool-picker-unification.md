# T10: Unify the two tool pickers (P1-10)

**Epic:** UI-AUDIT  
**Type:** Fix  
**Status:** Ready

## Description
Two parallel tool pickers expose divergent, differently-structured subsets:
- Top-bar dropdown (`draw_tool_dropdown`): Uses `TOOL_FAMILIES` constant — 24 tools, **missing `Tool::Calibrate`**. Families: Select(5), Review(4), Shapes(5), Paths(3), Measure(7).
- Left panel Toolbox (`draw_tool_groups`): Uses hardcoded arrays — 24 tools, **missing `Tool::Calibrate`**. Standalone Select + Review(8), Shapes(5), Paths(3), Measure(7).

Groupings differ: top bar puts Highlight/Strikeout/Underline/Squiggly in "Select" family; left panel puts them in "Review". Calibrate is omitted from both.

## Acceptance Criteria
```
Given Rubric is running
When the user opens the top bar "Tools" dropdown
Then all 25 tools appear including Calibrate
And the groupings match the left panel Toolbox
```

```
Given the user opens the left panel "Toolbox" tab
Then all 25 tools appear including Calibrate
And the groupings match the top bar dropdown
```

## Implementation Steps
1. [ ] Add `Tool::Calibrate` to `TOOL_FAMILIES` in `toolbar.rs` (new "Calibrate" family or in Paths)
2. [ ] Refactor `draw_tool_groups` to iterate over `TOOL_FAMILIES` instead of hardcoded arrays (single source of truth)
3. [ ] Verify both pickers show identical tool sets and groupings
4. [ ] Add regression test verifying both pickers contain all 25 tools including Calibrate

## Files to Modify
- `apps/rubric/src/ui/toolbar.rs` - `TOOL_FAMILIES`, `draw_tool_dropdown`, `draw_tool_groups`
- `apps/rubric/src/ui/toolbar.rs` (tests) - regression test for tool picker unification

## Dependencies
- None (bounded to toolbar.rs)

## Risks
- None — read-only data restructure; no behaviour change beyond adding Calibrate to both pickers
