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

## 9. Keyboard shortcuts at a glance

Open Help ▸ Keyboard Shortcuts… for the full list. The most used:

- `Ctrl+O` Open · `Ctrl+S` Save · `Ctrl+Shift+S` Save As
- `Ctrl+I` Import PDF · `Ctrl+P` Print
- `Ctrl+Shift+E` Export All Pages to PDF · `Ctrl+Alt+E` Export Page to PDF
- `Ctrl+Z` Undo · `Ctrl+Y` Redo · `Ctrl+A` Select All · `Del` Delete
- `Ctrl+D` Duplicate · `Ctrl+C` / `Ctrl+V` Copy / Paste Properties
- `Ctrl++` / `Ctrl+-` / `Ctrl+0` Zoom In / Out / Fit Page
- `Esc` Cancel current action / close dialog
- `V H S U Q T C N M R O D P Y L A I 1 2 3 4 5 6 7 K` — pick a tool

---

## 10. Accessibility

Rubric supports light, dark, and high-contrast themes (View ▸ Theme / View ▸
High Contrast). All toolbar buttons and context-menu items are named for
screen readers. Every tool has a single-key shortcut that works from the
keyboard without touching the mouse.

---

## 11. Files & locations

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
