# Rubric User Guide

Rubric is a free, cross-platform PDF markup, review, and measurement
application. You import a PDF, draw on it, measure it, review it, and export
marked-up copies — without ever modifying the original PDF.

---

## 1. Getting started

**Open a project.** File ▸ Open Project… (`Ctrl+O`) opens a `.rubric.json`
project file. A project stores your markups, scale, and preferences — not the
PDF itself.

**Import a PDF.** File ▸ Import PDF… (`Ctrl+I`) loads a PDF for marking up.
Rubric never modifies the source PDF; all markups live in the sidecar project
file.

**Start drawing.** Pick a tool from the toolbar or press its single-key
shortcut (for example `R` for Rectangle, `H` for Highlight, `1` for Length
measure). Click or drag on the canvas to place a markup.

**Save.** File ▸ Save Project (`Ctrl+S`) writes your `.rubric.json` sidecar.
Reopen it later to continue reviewing.

**First launch.** With no document open, the canvas shows a welcome panel:
one line on what Rubric is and three pointers - open a PDF from the File
menu (or `Ctrl+I`), where your markups live (a sidecar project file next
to the PDF), and where the tools are (the toolbar and the tool chest).
Click Open on the panel to pick your first PDF; the panel disappears as
soon as a document is open.

---

## 2. Tools (toolbar & shortcuts)

| Tool | Shortcut | What it does |
| --- | --- | --- |
| Select | `V` | Select, move, and resize existing markups |
| Highlight | `H` | Highlight text (snaps to text lines under the cursor) |
| Strikeout | `S` | Strike through text |
| Underline | `U` | Underline text |
| Squiggly | `Q` | Squiggly-line annotation |
| Text Box | `T` | Place a resizable text box |
| Callout | `C` | Text box with a leader tail |
| Sticky Note | `N` | Anchored comment pin with threaded replies |
| Stamp | `M` | Pre-set review stamp (Approved, Rejected, etc.) |
| Rectangle | `R` | Filled or outline rectangle |
| Ellipse | `O` | Filled or outline ellipse |
| Cloud | `D` | Cloud-shaped markup |
| Polygon | `P` | Multi-point closed shape |
| Polyline | `Y` | Multi-point open shape |
| Line | `L` | Straight line with optional arrowhead |
| Arrow | `A` | Line with arrowhead |
| Pen / Ink | `I` | Freehand ink stroke |
| Length | `1` | Measure a distance |
| Perimeter | `2` | Measure around a closed shape |
| Area | `3` | Measure surface area |
| Angle | `4` | Measure a three-point angle |
| Diameter | `5` | Measure a circle diameter |
| Radius | `6` | Measure a circle radius |
| Count | `7` | Place a numbered count marker |
| Calibrate Scale | `K` | Two-click reference segment to set page scale |

**Tip:** Every tool also appears in the context menu (right-click the canvas)
and in the View ▸ Tool Chest panel, where you can save and reuse style
presets.

---

## 3. Measurements & scale

Measurements need a page scale to convert PDF points into real units.

**Set the scale.** Choose View ▸ Calibrate Scale (click two points on canvas)…
or press `K`. Draw a two-click reference segment of a known real-world length,
then enter that length in the dialog. Rubric recomputes all measurements on
the page.

**Change units.** Open the Inspector ▸ Measure tab and pick a display unit
(points, inches, feet, millimetres, centimetres, metres, or a custom ratio).
Measurements recompute live.

**Show measurement labels on the canvas.** View ▸ Show Measurements toggles
the on-screen measurement readout under each measure markup.

**Unscaled pages are never measured silently.** A new page has no scale
(it would report paper points as if they were real units). The first time
you start a measurement on such a page, Rubric opens the Calibrate Scale
dialog so you can set the real scale before the reading is committed. You
can still measure at paper scale by clicking **Measure without scale** —
an explicit choice, never a fallback. Check **Don't ask again for this
project** to suppress the prompt for this project only (stored with the
project file, so each project decides for itself).

**Draw precise takeoffs with Shift.** Hold `Shift` while dragging a
length, diameter, or radius measurement and the endpoint snaps to the
nearest of horizontal, vertical, or a 45° diagonal from the start point —
the same behaviour the Line and Arrow tools have. Walls and straight runs
become exact without zoom-hunting for the pixel.

**Snap to existing geometry.** As a measure endpoint moves within 8 pixels
of a committed markup vertex on the same page, it locks to that vertex and
a small ring shows where. This works for length measurements, every vertex
of a perimeter or area path, and angle clicks. Snap wins over the Shift
constraint: chain room lengths wall-to-wall, or close an area exactly onto
an existing rectangle, and the quantities reconcile instead of being a few
pixels apart. Draw tools (Line, Arrow, Polygon, Polyline) are unaffected
and always follow the cursor exactly.

---

## 4. Review workflow

Every markup carries a review **status**: Open, In review, Approved, or
Rejected. The status controls the markup's colour and appears in the
Inspector ▸ Status legend and the Markups List.

**Change status.** Select one or more markups, then use the Inspector or the
Markups List status dropdown. With several markups selected, one dropdown
choice sets all of them in a single step (one Ctrl+Z undoes the whole
batch), and locked markups in the selection are skipped rather than
silently overridden. The status bar confirms the count, e.g. "Status set to
Approved for 3 markups".

- **Dirty marker:** an asterisk (`*`) appears in the title tab when the document has unsaved changes.
- **Selection count:** when text is selected, the status bar shows "X character(s) selected".

**Select several markups.** With the Select tool (`V`), click a markup and
the selection behaves like any editor: Shift+click adds or removes a
markup from the selection (the last one clicked is the primary),
Ctrl+click toggles membership without moving the primary, and dragging on
empty canvas draws a rubber band that selects every markup it touches.
Clicking empty canvas without a band clears the selection. Everything you
do afterwards applies to the whole set: dragging one selected markup moves
all of them together (one undo restores every position), Delete removes
them all at once ("Deleted 2 markups" in the status bar, one undo brings
both back), and the status dropdown above sets every member. Ctrl+A
selects every markup on the current page while the Markups List has the
pointer, and Esc always clears the selection. Selected rows highlight in
the Markups List so you can see the set while you work.

**Add comments.** Select a markup and open the Inspector ▸ Comments tab to
add threaded replies. Sticky Note markups (`N`) are comment pins you place
directly on the canvas.

**Placing a legend.** Pick the Legend tool in the markup palette and drag a
box on the page: the legend lands where you drop it, showing one row per
status (Open, In review, Approved, Rejected) with a swatch, the label, and
the count of markups in that status across the whole document. The counts
are live - change a markup's status anywhere and every legend updates on
the next repaint, with no refresh. Legends behave like any other markup:
move, resize, delete, and undo them normally, and they save and reload with
the project.

**Custom text stamps.** Alongside the five preset stamps (Approved, Rejected,
Draft, Check, Cross), the Stamp tool (`M`) accepts your own verdict text —
up to 32 characters, drawn in amber like the Draft stamp. Type the text in
the Inspector's stamp picker and place it with the Stamp tool; it saves and
loads with the project like any other stamp.

**Date a stamp automatically with %DATE%.** Include the literal token
`%DATE%` in a custom stamp's text (for example `CHECKED %DATE%`) and Rubric
draws the stamp's creation date in its place — `2026-12-16` style, UTC — on
the canvas and in exported pages. The stored text keeps the token, so a
project saved before the feature still loads unchanged, the stamp renders
the same date on every render that day, and the 32-character limit counts
the raw text including the token. Preset stamps (Approved, Check, ...) are
unchanged: tokens only expand in custom text.

**Apply a style.** Right-click a markup ▸ Copy Properties, select other
markups, then right-click ▸ Paste Properties. Or save a look as a preset in
the Tool Chest (View ▸ Show Tool Chest) and apply it to any selection.

---

## 5. Compare projects

Compare the current project against another `.rubric.json` (for example, a
saved copy from an earlier review round) to see what changed.

**Open the dialog.** File > Compare Project…, then pick the second
`.rubric.json`. The File menu entry is disabled until a project with an active
document is open.

**Read the result.** The dialog shows three sections — Added (N), Removed
(N), Changed (N) — each grouped by page. Rows show kind, author, subject and
status; changed rows also show the before -> after status when it differs. If
the two projects are identical, the dialog says so explicitly instead of
showing blank sections.

**Jump to a markup.** Click an Added or Changed row and Rubric switches to
that page, selects the markup, and closes the dialog. Removed rows are
report-only: the status bar tells you that markup no longer exists in the
current project. Esc or the close button dismisses the dialog at any time.

**Export to CSV.** Click **Export diff CSV...** in the dialog footer to write
the diff as an RFC 4180 CSV (`data/export.rs::write_diff_csv`, atomic write).
The save dialog defaults to `rubric-diff.csv`. The file has one row per
difference — columns:
`change,page,kind,author,subject,status_before,status_after,id` — so it opens
directly in a spreadsheet or feeds an audit script. The button is only
offered when there are differences to report; the status bar confirms the
export with the file name and row count (never the full path).

---

## 6. Exporting (the source PDF is never modified)

**Flattened PDF.** File ▸ Export PDF… bakes your markups onto a copy of the
source PDF, including any Bates stamps. Choose "Export Page to PDF…"
(`Ctrl+Alt+E`) for one page or "Export All Pages to PDF…" (`Ctrl+Shift+E`)
for the whole document. Multi-page exports run on a background worker: a
progress dialog shows the current page and a progress bar while the UI stays
responsive, and a **Cancel** button (or `Esc`) stops the export at the next
page boundary and removes any partial output, leaving no file behind. When
the export finishes the status bar confirms the written file; if it fails,
the status bar names the reason.

**Page image.** File ▸ Export Page Image… renders the current page with its
markups to a PNG.

**Print.** File ▸ Print… sends the current page to your system printer.

**Report.** File > Export Report... writes a summary of all markups,
grouped by status, author, or subject. Choose the format in the dialog:
text, JSON, or PDF. The PDF report starts with a title page showing the
document name, export date, and status counts, then one page per group
with an entry table and "Page N of M" footers - ready to attach to an
email or print without any other tooling. A successful export reports
the exported file name in the status bar.

---

## 7. Bates numbering (legal stamping)

View ▸ Tool Chest … no — Bates lives in the Inspector ▸ Settings tab. Enable
Bates numbering, set a prefix/suffix, start number, digit padding, corner
placement, and page range. Rubric shows a ghosted preview on the canvas and
bakes the sequence into every exported/printed page. The source PDF is never
touched.

---

## 8. Canvas navigation

- **Zoom:** wheel up/down, or View ▸ Zoom In / Out / Fit Page
  (`Ctrl++` / `Ctrl+-` / `Ctrl+0`), or the 50 / 100 / 200 % presets.
- **Pan:** hold `Space` and drag, or middle-drag.
- **Pages:** Page Up / Page Down, or the Pages sidebar (View ▸ Show Pages).
- **Full screen:** View ▸ Full Screen.

**Navigating pages.** Besides Page Up / Page Down and the Pages sidebar,
type a page number into the page box in the top bar and press Enter to
jump straight to it - out-of-range numbers are clamped to the first or
last page, and Escape restores the page you were on. The box follows the
current page as you scroll or move between pages.

---

## 9. Finding text

`Ctrl+F` (`Cmd+F` on macOS) opens a find bar over the top bar. Type a
term and press Enter; the bar counts matches honestly, showing "3 of 42"
or "No matches".

- **Step:** Enter or the Next button moves to the next match; Shift+Enter
  or the Previous button moves back. Both wrap at the ends.
- **Jump:** stepping to a match jumps to its page and highlights the
  matched text in the theme's selection colour, with the current match a
  stronger wash than the rest. The page scrolls to the hit's page, and the hit rect is centred on the canvas (not just the page). A match near the bottom of a tall page will scroll fully into view.
- **Close:** Escape closes the bar and the highlight stops painting.
  The bar is hidden again on the next `Ctrl+F` (state is kept for
  re-open, not reset).

Also bound: `F3` / `Shift+F3` step to the next / previous match without
opening the bar. `Ctrl+F` only; there is also an **Edit-menu Find** entry that opens it.

Search covers the PDF's own text, page by page, case-insensitively. It
does not search markup or comment text, and there is no whole-word or
match-case toggle.

---

## 10. Keyboard shortcuts at a glance

Open Help ▸ Keyboard Shortcuts… for the full list. The most used:

- `Ctrl+O` Open · `Ctrl+S` Save · `Ctrl+Shift+S` Save As
- `Ctrl+I` Import PDF · `Ctrl+P` Print
- `Ctrl+Shift+E` Export All Pages to PDF · `Ctrl+Alt+E` Export Page to PDF
- `Ctrl+Z` Undo · `Ctrl+Y` Redo · `Ctrl+A` Select All · `Del` Delete
- `Ctrl+D` Duplicate · `Ctrl+C` / `Ctrl+V` Copy / Paste Properties
- `Ctrl++` / `Ctrl+-` / `Ctrl+0` Zoom In / Out / Fit Page
- `Ctrl+F` Find (bar over the top bar) · Enter / Shift+Enter step matches
- `Esc` Cancel current action / close dialog
- `V H S U Q T C N M R O D P Y L A I 1 2 3 4 5 6 7 K` — pick a tool

---

## 11. Accessibility

Rubric supports light, dark, and high-contrast themes (View ▸ Theme / View ▸
High Contrast). All toolbar buttons and context-menu items are named for
screen readers. Every tool has a single-key shortcut that works from the
keyboard without touching the mouse.

---

## 12. Files & locations

- **Project file:** `.rubric.json` — your markups, scale, and preferences.
- **Source PDF:** referenced by path, never modified.
- **Recents:** stored in your OS config directory (not in the project file),
  so shared projects don't carry local paths.

---

## Need help?

- Help ▸ Check for Updates… — see if a new version is available.
- Help ▸ Report a Bug… — capture diagnostics locally, then send only when you
  choose to (no data leaves your machine without your consent).
- Source & releases: https://github.com/Perchemop/rubric-desktop

## Profiles

# Profiles
Note: The Profiles menu is currently hidden — this feature is planned for a future release

Profiles let one person keep several complete Rubric workspaces and switch between them without rebuilding a layout each time. A profile stores panel placement, toolbar configuration, theme override, measurement defaults, and canvas settings. It does **not** store your PDF, markups, project file, or recent-file list.

For the on-disk format, see [`docs/profile-schema.md`](docs/profile-schema.md).

---

## 1. What a profile is for

Use a profile when you repeatedly move between tasks such as reviewing,
measuring, and preparing markup stamps. The predefined profiles cover
the main personas; custom profiles cover everything else.

A profile is global to your user account, not to one project. Opening a
different `.rubric.json` project does not change the active profile. The
specification also leaves per-project overrides out of scope for this phase.

> **Screenshot placeholder — Profiles menu** — visual evidence pending.

---

## 2. Predefined profiles

Four predefined profiles are embedded in the binary, written to the profile
directory on first run if missing, and read-only. Duplicate one to make an
editable copy.

| Profile | Layout | Intended use |
|---|---|---|
| **Default** | Balanced layout with all panels visible and standard toolbars. | Everyday starting point and safe fallback. |
| **Review** | Left: Thumbnails + Bookmarks (tabbed). Right: Markups List + Properties (tabbed). Bottom: Status. Main toolbar: standard review tools. | Reading comments, checking statuses, and moving between pages. |
| **Measurement** | Left: Layers + Tool Chest (tabbed). Right: Properties + Measurements (tabbed). Rulers visible. Grid enabled with snap. Measurement toolbar visible. | Calibrated takeoffs and geometry checks. |
| **Markup** | Left: Tool Chest + Stamps (tabbed). Right: Properties + Layers (tabbed). Maximum canvas space and minimal toolbars. | Creating and applying reusable markup styles. |

Predefined profiles cannot be renamed or deleted. Exporting one produces a
custom, editable copy so the built-in profile stays intact.

> **Screenshot placeholder — predefined profiles** — visual evidence pending.

---

## 3. Switch profiles

1. Open the **Profiles** menu (under **View**).
2. Hover a profile to see its preview: name, description, and a short layout
   summary.
3. Select the profile. It is applied immediately, with no confirmation dialog.
4. Rubric restores the captured panel positions, toolbar order, theme override,
   measurement defaults, and canvas settings. The transition respects
   reduced-motion preferences.

Selecting **Default** returns the balanced factory layout.

> **Screenshot placeholder — profile preview tooltip** — visual evidence pending.

---

## 4. Create a profile

## 4. Create a profile

1. Arrange the panels, toolbars, rulers, grid, zoom, and page layout as wanted.
2. Choose **Profiles ▸ Save Current Layout…**.
3. Enter a unique name (1–64 characters). Names are case-insensitive, so
   `Review v2` and `review v2` cannot both exist.
4. Add an optional description (up to 256 characters) for the hover preview.
5. Choose whether the new profile becomes active, then confirm.

The file name is a sanitised kebab-case form of the profile name, for
example `My Review` → `my-review.rubric-profile`.

| Platform | Profile directory |
|---|---|
| Linux | `~/.config/rubric/profiles/` |
| macOS | `~/.config/rubric/profiles/` |
| Windows | `%APPDATA%\Rubric\profiles\` |

The directory is created automatically on first run. A maximum of 50 profiles
is enforced, with a warning at 45.

> **Screenshot placeholder — Save Profile dialog** — visual evidence pending.

---

## 5. Manage profiles

The **Manage Profiles…** dialog lists each profile with its type, last-modified
time, and available actions.

| Action | Behaviour |
|---|---|
| New | Create a profile from the current layout. |
| Duplicate | Copy a profile under a new name; this is how a predefined profile becomes editable. |
| Rename | Change a custom profile's display name and file name. Predefined profiles are excluded. |
| Delete | Remove a custom profile from disk and from the menu. Predefined profiles are excluded. |
| Import | Add a `.rubric-profile` file after validation and any needed migration. |
| Export | Write a `.rubric-profile` file to a chosen location. |
| Set default | Choose which profile loads on the next start. |

The dialog provides a preview area, search/filter by name, and keyboard
navigation.

> **Screenshot placeholder — Manage Profiles dialog** — visual evidence pending.

---

## 6. Import and export

### Export

1. Open **Manage Profiles…**.
2. Select a profile and choose **Export**.
3. Choose a destination and file name with the `.rubric-profile` extension.

Exporting a predefined profile creates a custom copy, so the exported file
can be edited and imported elsewhere.

### Import

1. Open **Manage Profiles…**.
2. Choose **Import** and select a `.rubric-profile` file.
3. Review any warning about migrated or reset settings.
4. The profile appears in the list and menu if validation succeeds.

Validation outcomes:

| File | Result |
|---|---|
| Current schema, valid JSON | Added as-is. |
| Older schema | Migrated in memory; a warning names reset fields; the original file is not rewritten. |
| Newer schema | Refused with a message to update Rubric. |
| Missing schema version or malformed JSON | Refused as not a valid Rubric profile. |
| Duplicate name | Refused; choose another name. |
| 50 profiles already present | Refused; delete an unused profile first. |

> **Screenshot placeholder — import migration warning** — visual evidence pending.

---

## 7. Auto-save on close

The first-close prompt is:

> Update active profile with current layout?
> **Yes** · **No** · **Don't Ask Again**

- **Yes** updates the active profile when the application closes gracefully.
- **No** leaves the profile unchanged.
- **Don't Ask Again** records the choice in app-level settings so later closes
  do not prompt.

Auto-save is intended for graceful shutdown only; an abnormal exit does not
write a possibly incomplete profile. Predefined profiles are read-only; the
safe expectation is to duplicate a predefined profile before relying on
auto-save for it.

> **Screenshot placeholder — first-close auto-save prompt** — visual evidence pending.

---

## 8. Keyboard shortcuts

No profile keyboard shortcut is shipped. The specification asks reviewers to
decide whether `Ctrl+1` through `Ctrl+4` should select the first four profiles.
Those combinations are **not safe to reuse as-is** because the current UI
already documents `Ctrl+1` / `Ctrl+2` / `Ctrl+3` for panel toggles in the
existing keyboard-shortcut notes.

Until a decision is made, use generic menu navigation:

| Key | Behaviour |
|---|---|
| Arrow keys | Move through profiles in the menu or dialog list. |
| `Enter` | Apply or confirm the selected action. |
| `Esc` | Close the menu or dialog without applying a pending change. |

Confirm the final shortcuts in the main
[`USER_GUIDE.md`](USER_GUIDE.md).

---

## 9. Troubleshooting

| Symptom | What to check |
|---|---|
| There is no Profiles menu. | Open **View ▸ Profiles…** or check that the app is up to date. |
| A profile does not appear after import. | Check that the file has the `.rubric-profile` extension, a `schema_version`, valid JSON, and a unique name. |
| Import says a newer Rubric version is required. | Use the profile with a newer Rubric build. Do not lower `schema_version` by hand; unknown fields would be ignored. |
| Rubric starts with Default and logs a warning. | The selected profile was invalid or incomplete and was skipped; validate it against `docs/profile-schema.md`. |
| A layout is only partly restored. | Panel docking (F-607) and toolbar customisation (F-608) must be enabled; check that both features are active. |
| A profile rename or delete is unavailable. | Predefined profiles are read-only; duplicate one first. |
| Auto-save did not run. | Auto-save runs on graceful close only. Check whether the active profile was custom and whether the preference was saved. |
| Saving fails with “disk full” or “permission denied”. | Free space or fix the profile directory permissions, then retry. Rubric keeps the previous file. |
| The profile limit warning appears. | Delete or merge unused custom profiles; the cap is 50. |

---

## 10. Implementation and review status

- Feature spec: `docs/spec/profile-workspace-system.spec.md` — **Approved** (2026-12-02).
- File format: `docs/profile-schema.md` — schema version 1; contract conflicts resolved.
- Dependencies: F-607 (panel docking/splitting) and F-608 (toolbar customisation) — **both shipped**.
- Implementation: **complete** — ProfileStore (CRUD + import/export), migrations, predefined profiles, profile manager UI, auto-save on close, all verified via headless tests and CI (PR #264).
- Screenshot placeholders remain pending visual evidence.

## Panel Docking

# Panel Docking and Splitting (planned F-607 — draft)

> **Status:** This guide describes the intended behaviour from the
> `F-607 panel docking and splitting specification`.
> The specification is `Draft — Pending Review`. This is design documentation,
> not a claim that edge docking, split panes, floating panels, panel shortcuts,
> or a Panel Access Bar are shipped in the current release.

Rubric panels are dockable views such as Thumbnails, Layers, Tool Chest,
Markups List, Properties, Stamps, and Measurements. The intended design lets a
user keep frequently used views visible at the edge of the canvas, split a
dock so two panels share the same space, group panels as tabs, detach panels
into floating windows or overlays, and restore a complete arrangement from a
predefined profile layout.

All examples below are planned user workflows. The source currently contains
the `PanelLayout` data model and shortcut helpers; availability in the product
depends on the unfinished implementation checklist in the specification.

## The panel areas

| Area | Role | Typical panels |
|---|---|---|
| Left dock | Page navigation and document structure. | Thumbnails, Layers, Tool Chest |
| Right dock | Context for the current selection or markup. | Properties, Stamps, Measurements |
| Bottom dock | Longer lists that benefit from a wide strip. | Markups List |
| Canvas | The PDF page workspace. Panels never become page content. | N/A |
| Panel Access Bar | Compact strip for opening or restoring hidden panels. | Configurable icon set |

Panel IDs are stable strings. The source inventory currently defines
`thumbnails`, `layers`, `tool_chest`, `markups_list`, `properties`, `stamps`,
and `measurements`. The Review layout also uses `bookmarks`, which appears as
`PanelId::Other("bookmarks")` and is not part of that seven-panel inventory.
This discrepancy is preserved here rather than resolved by inventing a new
inventory entry.

## Edge docking

A panel can be attached to the left, right, or bottom edge of the workspace.

1. Drag a panel tab toward an edge. A dock target highlights the strip that
   will receive it.
2. Drop on the left or right edge to create a vertical strip. Drop on the
   bottom edge to create a horizontal strip.
3. Drop onto an existing tab bar to add the panel to that bar as another tab.
4. Drag a tab out of the dock to return it to a floating state.

The visible arrangement is stored in `PanelLayout.left`, `PanelLayout.right`,
and `PanelLayout.bottom`. Each dock keeps its own tab order. Panel values in a
dock also carry `visible`, `dock_location`, and an optional `split_tree`.

### Resizing dock strips

Drag the divider between a dock and the canvas to change its size. The source
defaults are:

| Strip | Default width or height |
|---|---:|
| Left | `200.0` |
| Right | `260.0` |
| Bottom | `200.0` |

The intended UI rejects a drag below the minimum panel size with the message
`Minimum size reached`.

> **Animated GIF placeholder — edge docking:** drag a panel from the right edge
> into the bottom dock, then resize the strip. Replace with a real screen
> recording when F-607 is implemented and reviewed.

## Split wheel

The split wheel is the planned control for dividing one dock into two panes.

1. Hover over a panel header to reveal the split control.
2. Select left, right, top, or bottom to choose the split orientation.
3. Drag the divider to set the ratio.
4. Repeat a split inside a child pane to build a nested arrangement.

A split is represented by `SplitTree::Split { orientation, ratio, children }`.
The ratio is clamped between `0.05` and `0.95`, so no child can be collapsed
entirely through a ratio alone. `SplitTree::Leaf(PanelId)` represents the panel
at the end of a branch. The intended maximum split depth is four; attempting a
deeper split reports `Maximum split depth (4) reached`.

```rust
// Source-shaped example, not an applied setting.
DockedPanel {
    id: PanelId::Layers,
    visible: true,
    dock_location: DockLocation::Left,
    split_tree: Some(SplitTree::Split {
        orientation: SplitOrientation::Vertical,
        ratio: 0.55,
        children: [
            SplitTree::Leaf(PanelId::Thumbnails),
            SplitTree::Leaf(PanelId::Layers),
        ],
    }),
    tab_order: vec![PanelId::Layers],
    floating: None,
}
```

> **Animated GIF placeholder — split wheel:** open the split wheel, choose a
> direction, move the divider, and then nest one more split. Replace with a real
> screen recording after implementation.

## Tab groups

Several panels in the same dock share a tab bar. Selecting a tab brings that
panel to the front while the others remain open. Dragging a tab to another tab
bar moves it there; dragging it to an empty edge creates a new dock.

`DockedPanel.tab_order` records the order of panels in a group. The default for
a newly constructed `DockedPanel` is `[id]`, meaning that the panel is the only
tab until the user adds more.

Closing a tab hides that panel. The layout keeps its identity so a custom
shortcut or the Panel Access Bar can restore it without rebuilding the panel
from scratch.

> **Animated GIF placeholder — tab groups:** drag Markups List beside
> Properties, switch tabs, then close and restore one tab. Replace with a real
> screen recording after implementation.

## Floating panels

A panel can be detached from a dock. `FloatingPanel` records:

| Field | Meaning | Default in source |
|---|---|---|
| `panel_id` | The panel being floated. | Required |
| `position` | `[x, y]` position. | `[100.0, 100.0]` |
| `size` | `[width, height]`. | `[400.0, 300.0]` |
| `mode` | Floating presentation mode. | `windowed` |
| `monitor` | Optional monitor identifier. | `None` |

The source `FloatingMode` variants are `Windowed` and `Overlay`. A windowed
panel behaves as a separate floating window. An overlay stays above the canvas
without owning a full window. The F-607 specification also describes a
presentation workflow with a review panel on a second monitor; that workflow is
not a third `FloatingMode` variant in the current source.

Presentation floating panels are stored on the profile, not inside
`PanelLayout`. The `predefined_layouts::presentation()` function returns a clean
primary `PanelLayout` and leaves the floating panel to the profile layer. See
[`profile-schema.md`](docs/profile-schema.md) for the profile surface and
[`panel-layout-schema.md`](docs/panel-layout-schema.md) for the dock layout
contract. If a saved monitor is unavailable, the intended message is
`Saved monitor not found. Panel placed on primary monitor.`

> **Animated GIF placeholder — floating panels:** detach Properties, move and
> resize it, then place a Markups List overlay on a second monitor. Replace with
> a real screen recording after implementation.

## Panel Access Bar

The Panel Access Bar is a compact strip of icons for panels that are hidden or
floating. Its state is stored in `PanelLayout.access_bar`:

| Source field | Meaning | Default |
|---|---|---|
| `auto_hide` | Whether the bar hides until requested. | `false` |
| `visible_icons` | Panel IDs shown as icons. | Empty list |

A user can pin a frequently used panel to the bar, then click its icon to dock
or reveal it. When the bar is set to auto-hide, it appears near the relevant
edge and retreats after the panel is opened. The exact gesture and hover region
remain subject to specification review.

> **Animated GIF placeholder — Panel Access Bar:** pin Layers to the access
> bar, hide it, then restore it with one click. Replace with a real screen
> recording after implementation.

## Keyboard shortcuts

`PanelId::default_shortcut()` in the source maps the seven inventory panels as
follows:

| Shortcut | Panel | Notes |
|---|---|---|
| `Ctrl+1` | Thumbnails | Default mapping in `PanelId`. |
| `Ctrl+2` | Layers | Default mapping in `PanelId`. |
| `Ctrl+3` | Tool Chest | Default mapping in `PanelId`. |
| `Ctrl+4` | Markups List | Default mapping in `PanelId`. |
| `Ctrl+5` | Properties | Default mapping in `PanelId`. |
| `Ctrl+6` | Stamps | Default mapping in `PanelId`. |
| `Ctrl+7` | Measurements | Default mapping in `PanelId`. |

`panel_shortcuts.rs` is another source of truth for shortcut handling. Its
`ctrl_digit()` helper accepts digits `1` through `7`, but
`PanelShortcutRegistry::default()` currently registers only `Ctrl+1` through
`Ctrl+6`, mapped to Pages, Tools, Tool Chest, Inspector, Markups List, and
Quantities, and does not register Stamps. Names and coverage therefore differ
between these two source locations. This guide preserves both instead of
silently choosing one.

The intended custom-shortcut editor allows reassignment with a conflict check.
The planned error text is
`Shortcut Ctrl+X already used by Y. Change one.` Invalid profile-level panel
layout data is reported as `Panel layout in profile 'X' invalid. Using Default.`

## Predefined layouts

The predefined profile code currently exposes four layouts:

| Profile | Left dock | Right dock | Bottom dock | Floating |
|---|---|---|---|---|
| Default | Thumbnails, Layers | Properties, Stamps, Measurements | Markups List | None |
| Review | Thumbnails, Bookmarks | Properties, Markups List | Not listed | None |
| Measurement | Layers, Tool Chest | Properties, Measurements | Not listed | None |
| Markup | Tool Chest, Stamps | Properties, Layers | Not listed | None |
| Minimal | All hidden by default | All hidden by default | All hidden by default | None |
| Presentation | Clean primary arrangement | Clean primary arrangement | Clean primary arrangement | Secondary Markups List overlay |

There is a source/specification mismatch to keep visible: the specification
describes a Presentation profile layout, while `predefined_profiles()` currently
returns only Default, Review, Measurement, and Markup. Minimal is present in
`panel.rs` predefined layouts but is not yet one of the four profiles returned
by the profile factory. A user should not assume that every row above is
selectable in the current build.

Selecting a predefined layout is intended to replace the current arrangement,
not merge with it. Save a custom profile first if an arrangement should be kept
for later. Profile behavior and file format are documented separately in
[`profile-schema.md`](docs/profile-schema.md).

> **Animated GIF placeholder — predefined layout picker:** switch from Default
> to Review, then back to a saved custom layout. Replace with a real screen
> recording after implementation.

## Saving and restoring a layout

`PanelLayout` includes `schema_version: 1` (`PANEL_SCHEMA_VERSION = 1`). The
complete field list and JSON Schema are in
[`panel-layout-schema.md`](docs/panel-layout-schema.md). A profile embeds a
`PanelLayout` as its `panelLayout` value, so saving a profile is the intended
way to persist an arrangement across sessions.

The default empty layout has no docked panels, `access_bar.auto_hide = false`,
and an empty `visible_icons` list. The predefined layouts supply the common
starting arrangements listed above.

When a saved layout cannot be applied, the intended behavior is to fall back to
the Default layout and report the problem without discarding the user's profile
file. That report is a design intent, not a shipped guarantee.

## Status and open review points

- The feature specification remains `Draft — Pending Review`.
- The seven-panel inventory does not include `bookmarks`, although Review uses
  it.
- `PanelId::default_shortcut()` and `PanelShortcutRegistry::default()` disagree
  on names and on `Ctrl+7` / Stamps coverage.
- The specification mentions Presentation and Minimal arrangements that are not
  both exposed through `predefined_profiles()`.
- Floating presentation panels live on `Profile`; they are not part of the
  `PanelLayout` JSON object.
- No implementation, test pass, or release claim is made by this document.

Documentation was drafted on 2026-11-25 from the F-607 specification and the
current domain source.

## Toolbar Customization

# Toolbar Customization (planned feature — draft documentation)

> **Status:** F-608 is `Draft — Pending Review`. This guide describes the planned
> Toolbar Customization Dialog from
> `docs/spec/toolbar-customization.spec.md`.
> The dialog, custom toolbar runtime, per-profile toolbar persistence, and
> `Ctrl+Shift+T` shortcut are **not shipped** in the current release. Do not
> follow these steps as current product instructions.

Planned references:

- [Toolbar command reference](docs/toolbar-command-reference.md)
- Profiles (planned feature)
- F-608 specification

Toolbar customization is intended to let a reviewer keep status and comment
tools close, an estimator keep measurement tools close, and a markup author
keep stamp and shape tools close. The design is a four-pane dialog with a live
preview: changes made in the dialog should appear in the main window
immediately.

> **Screenshot placeholder:** four-pane Customize Toolbars dialog with a
> selected category, commands list, toolbar list, and ordered item list.
> Replace with reviewed evidence after the dialog is implemented and CI or
> hands-on verification is recorded.

## 1. Opening and navigating the dialog

The planned entry points are **Tools > Toolbars > Customize...** and
`Ctrl+Shift+T`.

| Input | Planned result |
|---|---|
| `Ctrl+Shift+T` | Open the modal dialog with Categories focused. |
| `Tab` | Move between Categories, Commands, Toolbars, and Items. |
| Arrow keys | Move within the focused pane. |
| `Enter` | Activate or select the highlighted item. |
| `Delete` | Remove the selected item from the current toolbar. |
| `Ctrl+F` | Filter the Commands pane by command name. |
| `Escape` | Close the dialog. |

The dialog is intended to remember the last selected category and toolbar for
the current session.

```text
+-------------------------------------------------------------------+
| Customize Toolbars                                    [Reset] [X] |
+-------------------+-------------------+----------------+----------+
| Categories        | Commands          | Toolbars       | Items    |
| [x] Selection     | [icon] Select     | Main Toolbar   | Select   |
| [x] Markup        | [icon] Pan        | Quick Access   | Highlight|
| [ ] Measurement   | [icon] Zoom In    | Properties     | Length   |
| ...               | ...               | Custom         | [divider]|
+-------------------+-------------------+----------------+----------+
```

## 2. Pane behaviour

| Pane | Planned contents | Notes |
|---|---|---|
| Categories | Checkable category filters. | Checked categories filter what appears in Commands. |
| Commands | Icon, name, and shortcut for each available command, plus a Divider pseudo-command. | Commands are draggable into Items. `Ctrl+F` filters this list. |
| Toolbars | Main Toolbar, Quick Access Area, Properties Toolbar, and custom toolbars. | Show/hide checkbox and lock state per row; New, Rename, and Delete act on custom toolbars. |
| Items | Ordered tools in the selected toolbar. | Drag to reorder; `Delete` removes a tool or divider. |

The specification says “7 command categories,” but it lists eight. The current
domain source also exposes eight categories in `CommandCategory::ALL`. The
planned Categories pane should be treated as eight rows until review resolves
the conflict:

1. Selection & Navigation
2. Markup Tools
3. Measurement Tools
4. Review & Comment
5. Edit & Modify
6. View & Display
7. File & Project
8. Advanced

See the [command reference](docs/toolbar-command-reference.md) for the exact IDs,
names, shortcuts, and descriptions currently present in the command registry.

## 3. Adding, removing, and reordering tools

Planned workflow:

1. Open **Tools > Toolbars > Customize...** or press `Ctrl+Shift+T`.
2. Select the destination toolbar in the Toolbars pane.
3. Check one or more categories in Categories.
4. Drag a command from Commands into the Items pane at the desired position.
5. Drag items inside Items to reorder them.
6. Select an item and press `Delete`, or drag it back to Commands, to remove it.
7. Drag the Divider pseudo-command into Items to create a vertical separator.
8. Leave the dialog to apply the live preview to the main UI.

| Action | Planned result |
|---|---|
| Drag Commands → Items | Add the tool at the drop position. |
| Drag within Items | Reorder tools or dividers. |
| `Delete` in Items | Remove the selected tool or divider. |
| Drag Items → Commands | Remove the selected tool from the toolbar. |
| Drop on an invalid target | No change; the tool returns to its source. |

> **Screenshot placeholder:** Commands pane with a tool being dragged into the
> Main Toolbar Items list, showing the insertion marker and live preview.

## 4. Custom toolbars

The planned **New Toolbar** flow asks for a name, creates an empty custom
toolbar, and adds it to the Toolbars pane. Custom toolbars can then be filled
from Commands, renamed, deleted with confirmation, made visible or hidden, and
docked or floated by the planned toolbar runtime.

| Rule | Planned behaviour |
|---|---|
| Name length | 1–64 characters after trimming whitespace. |
| Name uniqueness | Case-insensitive across the active profile. |
| Maximum | 20 custom toolbars per profile. |
| Predefined toolbars | Main Toolbar, Quick Access Area, and Properties Toolbar cannot be renamed or deleted. |
| Delete confirmation | Removing a custom toolbar also removes its tools from that toolbar. |

The source reports an error when a 21st custom toolbar is attempted and when a
name duplicates an existing toolbar. The planned messages are listed in
[section 9](#9-errors-and-recovery).

> **Screenshot placeholder:** custom toolbar named “Redaction Tools” with
> New, Rename, and Delete controls visible and Main Toolbar controls disabled.

## 5. Quick Access Area

The Quick Access Area is planned as a flexible top-right strip for the tools a
person uses most often. The specification calls for **5–12 tools** and vertical
dividers for grouping. The domain source currently defines `MAX_TOOLS = 12`,
`MIN_TOOLS = 0`, and validates only the upper bound. This difference is left
visible rather than silently changing either document.

```text
Quick Access: [Select] [Highlight] [|] [Length] [Area] [Save]
```

| Requirement | Planned behaviour | Current source note |
|---|---|---|
| Tool count | 5–12 user-defined tools. | `QuickAccessConfig::is_valid()` rejects only more than 12. |
| Growth | Area grows and shrinks horizontally as tools are added or removed. | Runtime is planned. |
| Reorder | Drag inside the area to change order. | Runtime is planned. |
| Dividers | Divider pseudo-command creates a vertical separator. | `ToolbarItem::Divider` is defined in the domain. |
| Visibility | Always visible unless the active profile explicitly hides it. | Profile integration is planned. |

> **Screenshot placeholder:** Quick Access Area with five tools, one divider,
> and the toolbar growing after a sixth tool is added.

## 6. Properties Toolbar

The Properties Toolbar is planned as a fixed-structure context toolbar. The
customization dialog may show or hide it, but tools cannot be added to or
removed from it.

| Behaviour | Planned result |
|---|---|
| No markup selected | Toolbar hidden. |
| Markup selected | Toolbar appears with relevant property controls. |
| Empty canvas selected | Toolbar hides again. |
| Dialog checkbox unchecked | Auto-show is disabled; the toolbar stays hidden. |
| Drag a command onto its Items list | Drop rejected; structure remains fixed. |

Planned controls are Color, Line Weight, Opacity, Fill, Font Family, Font Size,
Line Style, and Arrow Style, shown as appropriate for the selected markup.

> **Screenshot placeholder:** Properties Toolbar visible below the main
> toolbar while a rectangle is selected, then hidden when the selection is
> cleared.

## 7. Toolbar lock and per-toolbar override

The planned global **Lock Toolbars** toggle hides drag handles and prevents
movement. When global lock is active, custom toolbars are intended to have an
independent override so one custom toolbar can remain movable while the rest
stay locked. Lock state is intended to be saved with the active profile.

| State | Intended UI result |
|---|---|
| Global lock off | Handles visible; toolbars can be moved. |
| Global lock on | Handles hidden; toolbars cannot be moved. |
| Global lock on plus custom override off | That custom toolbar shows a handle and can be moved. |
| Profile switch | Restore the lock state stored with the profile. |

Source note: `ToolbarLockState::is_locked()` currently returns `false`
immediately when `global_locked` is false, so a `true` per-toolbar override
does not lock a toolbar while global lock is off, despite the field comment.
The planned override behaviour above applies while global lock is active, as
described by the specification.

> **Screenshot placeholder:** globally locked main toolbar with hidden handles
> and one unlocked custom toolbar showing a drag handle.

## 8. Profiles and reset

Toolbar visibility, item order, custom toolbars, Quick Access contents, and
lock state are intended to be part of the active profile. Applying a profile
should restore that complete toolbar configuration; saving a profile should
include the current toolbar state. Predefined profiles are intended to carry
workflow-specific defaults, such as measurement tools prominent in the
Measurement profile.

| Reset action | Planned scope |
|---|---|
| Reset to Defaults | Restore the active profile’s factory toolbar configuration after confirmation. |
| Reset All Profiles | Restore every profile’s toolbar configuration after confirmation. |

Profile storage itself is F-606 and remains a draft. See
Profiles (planned feature) and
[`docs/profile-schema.md`](docs/profile-schema.md) for the current contract and
its unresolved conflicts.

## 9. Errors and recovery

These are the planned user-facing messages from the F-608 error table. They are
not current release behaviour.

| Condition | Planned message | Recovery |
|---|---|---|
| Duplicate toolbar name | `Toolbar 'X' already exists. Choose a different name.` | Focus and highlight the name field. |
| 20 custom toolbars already exist | `Maximum 20 custom toolbars reached. Delete unused toolbars first.` | Disable New Toolbar or block creation. |
| Empty, over-long, or reserved name | `Invalid toolbar name. Use 1-64 characters.` | Focus the name field. |
| Invalid drop target | No message. | Visual reject; tool returns to source. |
| Corrupt profile toolbar config | `Toolbar config in profile 'X' invalid. Resetting to defaults.` | Reset the profile toolbar state. |
| More than 12 Quick Access tools | `Quick Access limited to 12 tools. Remove tools to add more.` | Block the addition and highlight the area. |

## 10. Known source/spec differences

These differences are documented for reviewers and implementers:

- The specification says seven categories but lists eight; the domain enum has
  eight entries including `Advanced`.
- Some source comments say Markup Tools has 15 commands, while the registry
  contains 16 including Stamp Presets.
- Registry IDs are short strings such as `sel`, `hl`, and `ln`. Tests and the UI
  fallback list use longer IDs such as `select`, `highlight`, and `length`.
- Four registry shortcut strings contain a trailing space:
  `Ctrl+Shift+] `, `Ctrl+Shift+[ `, `Ctrl+] `, and `Ctrl+[ `.
- `Pan` and `Highlight` both register `H`; the shortcut strings are metadata
  and are not proof that an active keybinding exists.
- The Quick Access specification minimum is 5, while the source soft minimum
  is 0.
- Per-toolbar lock overrides currently take effect only under global lock, as
  described in [section 7](#7-toolbar-lock-and-per-toolbar-override).

Documentation was drafted on 2026-11-25. It does not mark F-608 implemented or
shipped.
