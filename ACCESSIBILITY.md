# Accessibility Statement

## Commitment

Rubric is a desktop PDF markup and measurement tool. Its users read
documents, mark them up, and take measurements — some of them with
disabilities. Accessibility is treated as an engineering requirement, not a
future nicety: **nothing about disabled users without disabled users**
(accessibility reports count as expertise, not complaints).

## Target standard

Desktop GUI applications have **no direct WCAG equivalent**, but the
*intent* of **WCAG 2.2 AA** is adopted wherever egui allows it. Each item
below maps an AA principle to the desktop context, and each is tested by
URLs or manual checks, not by assertion.

## Priorities (in order)

1. **Full keyboard operation** — every panel, tool, dialog, and menu is
   usable without a mouse. The README documents the global shortcuts
   (Ctrl/Cmd combos, Esc, Delete, page navigation); the per-tool single
   keys are shown on each tool's tooltip and in the context menu.
   Shortcuts are single-key when safe (Esc, Delete, Space) and Ctrl/Cmd-prefixed
   when they collide with text entry (Save, Undo, Redo).
2. **Visible focus and cancel** — the active tool, hovered surfaces, and
   in-progress input always have a visible state; Esc is a managed escape
   from every modal state (drag-in-progress, dialogs, popups) — it never
   commits the gesture it cancels.
3. **Non-colour-only information** — semantic differences are carried by
   shape/text (tool icons differ in silhouette; error states add text, not
   just red flashes; grid/snap/ruler states toggle visible controls).
4. **Contrast** — UI text is kept comfortably above contrast requirements in
   both the light and dark (F-602) themes; report anything
   that reads badly and it will be fixed in the theme tokens, not locally.
5. **Screen-reader semantics** — egui exposes widgets' roles to OS
   accessibility on supported platforms; text labels are real text, images
   have alternatives, and counting on hover hints alone is avoided.

## Known limitations

Recorded honestly, in changelog-visible form:

- Interaction is heavily pointing-device-and-shortcut based; there is no
  "tap-free" pure-serial-command mode. Keyboard paths exist, so workarounds
  may always be found — please open an issue for any that do not.
- egui's OS-level accessibility bridge is incomplete upstream; a screen
  reader may not get rich tree semantics for the canvas. The canvas interior
  is a drawing surface (like a PDF viewer); its contents are conveyed by
  the document and measurements readouts in text panes.
- Measurement values are colour-coded per tool *and* textually labelled —
  no auxiliary depth-only rendering (no reliance on stereo/3D cues).

## Supported environments

Desktop, all bundled platforms: Linux x86_64/arm64, macOS arm64,
Windows x86_64. Web/WASM is **not** currently targeted, so web-only
guidance does not apply. Minimum window size and responsive panel layout
are verified per release on the primary (Linux) platform.

## Reporting an accessibility barrier

Use the **Accessibility report** issue template (it asks for impact,
reproduction, environment/AT already at expected severity, and what you
expected to happen), or label an issue `a11y` / `accessibility` if writing
free-form. Accessibility impairment can block use entirely, so these
reports are triaged with the same priority as High-severity bugs.
The PR checklist requires any UI change to pass the accessibility review
items (`.github/PULL_REQUEST_TEMPLATE.md`).

## Specification detail (F-605)

# Accessibility (spec F-605)

Rubric aims to be usable by keyboard and assistive-technology users as far as
the egui/eframe toolkit allows. This document records the audit and the
remaining, honest limitations.

## Contrast audit (WCAG 2.x)

The contrast maths live in the domain (`src/domain/a11y.rs`): relative
luminance, contrast ratio, and the AA/AAA thresholds. The UI palette audit runs
as a headless unit test (`src/ui/theme.rs::shipped_palettes_meet_wcag_contrast`)
so a palette regression fails CI.

Requirements applied:

| Pair | Level | Result |
|---|---|---|
| Light body text on panel / window / extreme bg | AA normal (≥ 4.5:1) | pass |
| Dark body text on panel / extreme / faint bg | AA normal (≥ 4.5:1) | pass |
| Dark-theme link (Accent 2) on panel | AA normal (≥ 4.5:1) | pass |
| Light/dark text on the accent **selection fill** | AA large (≥ 3:1) | pass |

Body text colour is now set explicitly (`override_text_color`) per theme rather
than inherited from egui defaults, so the audited values are the ones actually
rendered.

### High-contrast mode (a11y A3 / proposal P2-15)

**View ▸ High Contrast** switches both themes to maximum-contrast palettes:
pure `#000000` text on solid `#FFFFFF` (light) or `#FFFFFF` on `#000000` (dark),
1 px widget borders on every control, and a high-contrast selection fill
(white-on-navy in light, black-on-amber in dark). The flag is persisted in
`AppPrefs.high_contrast`. A headless test
(`src/ui/theme.rs::high_contrast_palettes_meet_wcag`) asserts the high-contrast
text pairs clear **WCAG AAA** (≥ 7:1) and links/selection clear **AA**.

### Known, accepted limitation

The brand accent `#E4572E` reaches ~3.7:1 against white — enough for large text
and UI components (AA large) but **not** 4.5:1 for normal-size text. It is used
as a selection/emphasis **fill**, never as body text, so this is acceptable; the
dark theme's link colour uses the lighter brand "Accent 2" `#FF7A45` (≥ 4.5:1
on the indigo surface). Status colours (amber/green/red) are used as small
dots/legend swatches, not body text; they are paired with a text label, so
colour is never the only signal.

## Keyboard reachability

- Every tool has a single-key shortcut (`Tool::shortcut_key`, spec F-601);
  the toolbar button tooltip shows it.
- Menu commands, undo/redo (`Ctrl+Z`/`Ctrl+Y`), save (`Ctrl+S`), page
  navigation (`Page Up`/`Page Down`), Esc/Del are all bound in `logic()`.
- egui focus/tab navigation is enabled for the shell; text fields and combos
  take keyboard focus normally.
- The canvas is a pointer surface by design (drawing and hit-testing); the
  Inspector provides the same properties as focusable widgets, so any markup
  attribute can be edited without the pointer.

## Names and tooltips

Icon-only controls carry a descriptive tooltip so their purpose is not conveyed
by the glyph alone: layer visibility/lock and reorder (▲/▼), and the page
navigation arrows (◀/▶, whose label reads “Page n/N”).

## Focus visibility audit (audit follow-up A2)

**What egui 0.36 gives us.** A focused widget is drawn with the **`active`
widget visuals**: `Response::widget_state()` maps `has_focus()` to
`WidgetState::Active`, which selects `visuals.widgets.active` (background fill,
border stroke, text colour, corner radius). Some widgets add an explicit focus
indicator on top — `Label`/`SelectableLabel` and `Hyperlink` draw a 1 px
underline when `has_focus()`.

**What cannot be customised.** egui 0.36 exposes no dedicated focus-ring token
(`focus_stroke` does not exist on `Visuals`/`WidgetVisuals`), so the ring cannot
be styled separately from the pressed state. `Visuals::debug.show_focused_widget`
draws a purple rectangle but is a debug aid, not a production indicator.

**Audit result.** Keyboard focus is visible in Rubric: every interactive widget
takes the `active` visuals on focus, whose colours are covered by the WCAG audit
above, and the shape-only 4 px corner radius keeps the focused state distinct
from the resting state. **High-contrast mode strengthens this further**: the 1 px
widget borders are applied to the `active` state too, so the focused control gets
a full black/white outline. Recorded limitation: a separately styled focus ring
is not possible in egui 0.36 and is re-checked whenever the toolkit is upgraded.

## Icon-only controls when panels are narrow (audit follow-up A4)

Panels carry minimum widths that keep their text labels visible (Tools 180 px,
Tool Chest 170 px, Inspector 240 px, Pages 120 px), so narrow panels do not
collapse to icons only. The genuinely icon-only controls — layer eye/padlock,
layer reorder ▲/▼ and the page-navigation arrows — all carry descriptive
tooltips, and the toolbar pairs every tool icon with a text label (P0-1). No
additional text labels are required; re-check if a future panel is added with a
width below its label.

## Remaining limitations (tracked)

- **Automated visual evidence (guide II.27.12).** Rendering real widgets to PNG
  under `egui_kittest` needs a `Host`/plain-`Ui` seam in `RubricApp`. Tracked as
  gap G4 in `docs/guide-compliance.md`; deferred to v0.3.
- **Screen-reader activation on Linux.** egui uses AccessKit; on Linux this
  depends on AT-SPI being present at runtime. No platform-specific glue is
  shipped.
- **Full a11y-tree audit.** A widget-by-widget AccessKit tree dump is not yet
  asserted in CI; the contrast audit is the machine-checked part of this pass.

## Async page background (Slice 5)

While a page's PDF background is rendering on the worker thread, the canvas
shows the paper-white page with a muted centred "Rendering page..." label, and
markups stay interactive on top. The label is decorative (the page number and
content remain in the status line and the Markups List), so it is
intentionally not announced as an alert, and the state clears within one
render cycle. For screen-reader users the canvas placeholder carries no state
worth announcing; the existing page and status announcements remain the source
of truth.
