# Rubric — Future Expansion Report

Prepared 16/12/2026. Decision: **finish Rubric as a standalone PDF markup,
review and measurement application first.** Do not build Cadence integration,
enterprise connectors or AI automation into the core until Rubric is complete,
stable and useful without them. Options below are recorded so current
architecture decisions do not block them — not as current development scope.

## Current base

Rubric already provides: cross-platform Rust/egui desktop app; PDF markup and
review; highlight/strikeout/underline/squiggly/text/callout/note/stamp tools;
rectangle/ellipse/cloud/polygon/polyline shapes; line/arrow/ink paths; length,
perimeter, area, angle, diameter, radius and count measurements; page scale and
unit conversion; markup status, subject, author, comments and layer/toolset
grouping; named takeoff conditions; Quantities panel (linear, area, perimeter,
wall surface, count); CSV quantity export; flattened PDF, page PNG, print and
summary report exports; Bates numbering; .rubric.json persistence; offline
operation with no telemetry or automatic network activity.

## Definition of fully finished

Rubric is finished when a construction professional can complete a full review
and takeoff workflow reliably, recover from errors, exchange files and trust
the output.

Completion gates:

1. Core workflow: open large drawing sets, navigate, mark up, measure, review,
   save, reopen, export and print without data loss.
2. Measurement trust: scale, units, geometry and quantity totals tested against
   known drawings and edge cases.
3. Project integrity: corrupt/missing/moved/superseded PDFs produce clear
   recovery paths; project files versioned and migratable.
4. Performance: large PDFs, many pages, heavy markup sets usable on modest
   hardware and low-powered laptops.
5. Accessibility: keyboard operation, themes, contrast, focus order,
   screen-reader behaviour meet stated commitments as far as the platform
   allows.
6. Packaging: installers/archives work per platform; PDF rendering deps
   bundled or clearly resolved; updates and crash reporting user-controlled.
7. Documentation: user guide, measurement method, file format, privacy
   behaviour, known limits, contributor instructions current.
8. Quality: fmt, lint, unit/integration tests, release checks pass; known
   defects triaged; release blockers closed.
9. Real use: at least one complete drawing review and one complete takeoff
   performed end to end, issues fed back into the product.
10. Standalone value: fully useful with no Cadence, no AI provider, no account,
    no network connection.

Only after these gates are met should the expansion options below be
prioritised.

## Product boundary

Rubric owns: PDF documents and drawing revisions; markups, comments and review
status; measurement geometry and scale; takeoff conditions and quantities;
drawing evidence, page references and coordinates; issue pins (RFIs, clashes,
defects, variations); issued markup PDFs and quantity reports.

Rubric does not own: programme logic, dates, float or earned value; accounting,
purchase orders or supplier payments; BIM authoring or 3D model creation; CRM,
lead generation or sales routing; contractual interpretation; crane lift
engineering or safety certification; mandatory cloud collaboration.

## Expansion options (after finished; selected by user demand and maintenance capacity)

### R1 — Document register and revision control (highest)
Purpose: make every markup and quantity defensible against a known drawing
revision. Possible scope: multi-document register (discipline, drawing number,
revision, status, issue date); filename/title-block assisted metadata entry,
always user-confirmed; SHA-256 fingerprinting and duplicate detection;
superseded-document state without deleting old markups; revision comparison
(align, overlay, changed-region highlights, side-by-side); carry-over review
for open markups and quantities (still valid / moved / superseded / closed);
transmittal import/export in CSV and JSON.
Acceptance: a revised drawing never moves or deletes existing evidence
silently; every report states document number, revision and page; every
quantity traces to contributing markups and the exact revision measured.

### R2 — Assisted takeoff (high; deterministic reconciliation before hosted AI)
Purpose: speed counting/measurement while keeping quantities checked and
traceable. Deterministic aids first: repeat-symbol candidates (vector data),
similar-shape candidates, duplicate/overlap/unmeasured-page warnings, scale
consistency checks, schedule reconciliation (doors, fixtures, fittings,
equipment), matched/missing/extra schedule items, waste/laps/allowances/
rounding as separate auditable fields. Optional AI layer: candidate counts,
boundaries, labels and condition assignments as ghost markups; review queue
(accept, edit, reject, narrowly scoped bulk accept); proposal provenance
retained after acceptance; rejected proposals leave quantities unchanged.
Never claim full automatic takeoff from raster drawings — the claim is
*assisted, checked takeoff*.

### R3 — Tender reader (medium-high)
Purpose: turn a tender pack into a checked scope, obligation and clarification
register. Scope: classify drawings/specs/scope docs/conditions/programme/
pricing schedules/addenda; propose extraction of inclusions, exclusions,
provisional sums, prime-cost items, long-lead items, access constraints,
working hours, milestones, submission requirements, clarification candidates;
link items to document/revision/page/coordinates/source text; compare addenda
for new/changed/deleted requirements; export registers to CSV, JSON, PDF.
Guardrail: Rubric extracts and organises; it does not decide contractual
meaning. Ambiguous items flagged for human review.

### R4 — Clash, mismatch and pre-pour review (high for commercial construction)
Scope: discipline overlay sets (arch/structural/hydraulic/mech/elec/fire/civil);
registration points and scale/orientation checks; issue pins (pipe-through-
footing, duct-through-beam, under-slab services, penetrations, clearances,
ceiling-zone conflicts, dimension mismatches); deterministic geometry checks
(crossing lines, overlapping zones, revision mismatches); AI candidates with
paired evidence from both drawings; pre-pour checklist (slab, drainage,
structural, services); RFI drafts with cropped evidence.
Acceptance: a clash cites at least two evidence locations or states why only
one exists; closure requires a response, revised document or explicit risk
acceptance; false positives measured on completed projects before accuracy
claims.

### R5 — RFI, variation and defect registers (high; natural extension of status + comments)
Scope: issue register (type, owner, due date, status, discipline, evidence);
RFI composer (question, background, evidence crops, affected drawings,
required-by date); variation evidence pack (instruction, before/after revision,
affected quantities, photos); defect mode (plan pin, photo, voice note,
transcript draft, trade, due date, rectification evidence); ageing/overdue
views; CSV/JSON/PDF exports. Voice transcription optional; the recording and
reviewed transcript are the record; an unreviewed transcript is a draft.

### R6 — Site-logistics and induction markups (medium; after revision + issue workflows)
Scope: symbols/layers (fence, gates, crane, hoist, sheds, amenities, laydown,
loading zones, pedestrian/vehicle routes, exclusion zones, services, emergency
assembly); stage sets (establishment, structure, facade, fit-out, handover);
crane slew/exclusion overlays from user-entered radius and restrictions;
induction PDF/PNG + short brief from approved annotations; stage comparison.
Guardrail: records the plan; does not certify crane safety, traffic management
or regulatory compliance.

### R7 — Quote support export (medium-low; export quality over internal pricing)
Scope: quantity export with condition, unit, location, revision, checked
status; exclusions, allowances, unresolved tender items; rate fields only as
imported reference data (dated, sourced); quote-ready CSV/JSON. Rubric does
not own margins, supplier pricing, purchase orders or accounting.

### R8 — Optional enterprise connectors (low until standalone + file exports mature)
Aconex (documents, RFIs, defects, transmittals); Office 365 (user-selected
folders first; direct integration only if demand proves it); Microsoft
Business Central (quantity/procurement handoff); generic CLI/webhook
automation for scheduled exports. Each connector needs: dry-run preview, field
mapping, idempotency keys, retry limits, error report, audit event, disconnect
path, credentials in the OS keyring (never in project files).

### Future Cadence integration option (later; not a reason to delay finishing)
If both applications are finished and integration is approved, Rubric could
export a versioned bundle: project identity; document/revision references;
markup and evidence references; checked quantities; RFI/clash/defect/variation
records; location or zone tags; attachments with SHA-256 hashes; proposal and
approval provenance. Cadence returns activity references, required-by dates,
blocked status and progress-by-area states for display.
Rules if built: import is preview-first; UUIDs identify shared records;
conflicts are shown, not resolved by timestamp alone; Rubric quantities never
change because Cadence imported them; Cadence dates never change merely
because Rubric exported an issue; both apps remain fully usable without the
other.

## AI governance for any future AI option
AI is optional (local model, user-supplied key or enterprise provider). The
user previews pages, crops, text and metadata before anything leaves the
machine. Provider, model, template version, input hashes and output are
recorded. Structured output validates before display. Confidence means model
confidence, not truth. Accept/edit/reject actions are recorded. AI cannot issue
RFIs, send connector updates or change quantities without explicit user
action. Evaluation uses completed projects with known outcomes and measures
false positives, missed items, quantity error and reviewer time saved. Rubric
remains fully useful with AI disabled.

## Security and privacy
No telemetry, account or background network activity in the core. Connector
credentials stay in the OS keyring. Export preview warns about attachments,
personal details, rates and commercially sensitive fields. Redaction profiles
for client, subcontractor, tender and internal issue. Import validation covers
malformed files, duplicate UUIDs, unsupported schema versions, oversized
attachments, unsafe paths. Issued exports include a SHA-256 manifest where
practical.

## Testing required before expansion
Geometry and scale tests for every measurement type; quantity aggregation and
traceability tests; save/load and migration tests; export tests (PDF, PNG,
CSV, JSON, print); large drawing-set performance tests; accessibility checks;
packaging tests on supported platforms; regression tests for every fixed
data-loss or measurement defect. Expansion features then add their own tests
(e.g. proposal rejection must leave project state unchanged; revision
carry-over must preserve original evidence).

## Risks
- Scope creep: Rubric becomes a construction ERP. Control: product boundary.
- False AI confidence: fluent extraction hides wrong quantities or clashes.
  Control: evidence links and review queues.
- Revision drift: markups point to superseded drawings. Control: document
  register and carry-over review.
- Connector fragility: enterprise APIs and permissions change. Control: file
  exchange first, isolated adapters.
- Commercial sensitivity: rates and claim material leak through exports.
  Control: preview and redaction.
- Performance: large PDFs and markup sets slow modest hardware. Control:
  paging, indexing, lazy loading, performance budgets.
- Legal overclaim: tender extraction or logistics plans mistaken for
  professional advice. Control: label assumptions and reviewer responsibility.

## Recommended order after Rubric is finished
1. Document register and revision carry-over.
2. RFI, clash and defect registers.
3. Deterministic takeoff reconciliation.
4. Clash and pre-pour review aids.
5. Tender reader.
6. Site-logistics and induction markups.
7. Quote support export.
8. Optional AI proposal layer where deterministic aids are insufficient.
9. Aconex and other enterprise connectors.
10. Cadence integration bundle.

## Explicit non-goals
Lead generation, CRM or sales routing; BIM authoring or photorealistic
rendering; full estimating/accounting/ERP replacement; real-time multi-user
cloud editing; automatic contractual interpretation; crane lift engineering or
safety certification; AI-only takeoff or issue closure; mandatory accounts,
subscriptions, telemetry or hosted storage.

## Product test
A feature belongs in Rubric if it improves document evidence, measurement,
review or issue capture. If it mainly calculates programme consequences, sells
work, renders a model, moves money or runs another business process, it
belongs elsewhere.
