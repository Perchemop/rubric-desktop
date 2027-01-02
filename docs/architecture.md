# Architecture

## Goals
- Domain-first: all core logic (geometry, markups, measurements, documents, projects, history) is pure Rust and testable without a GUI.
- Cross-platform desktop: eframe/egui for one binary across Linux/macOS/Windows.
- Local-first: projects saved as JSON; no network, no cloud.
- Deterministic: UUIDs, timestamps (UTC), explicit coordinate spaces.
- Extensible: easy to add markup kinds, measure kinds, units, persistence backends.

## Layers
- `src/domain/`: core types and algorithms (geom, units, style, markup, document, project)
- `src/data/`: serialization/persistence (store, error)
- `src/ui/`: rendering and interaction (app, canvas, toolbar, inspector, theme, icons)
- `tests/`: black-box/domain tests
- `assets/`: branding assets

## Coordinate system
PDF points (1 pt = 1/72 inch), origin at top-left, y down. All canvas/geometry maths in page space. Screen mapping: `screen = origin + pan + (pt * zoom)`.

## Page origin and transform
The page origin is canvas-relative, not a window constant. Each frame, the canvas panel records `ui.available_rect_before_wrap()` into `UiState::canvas_rect`, and the page origin is computed as `canvas_rect.min + CANVAS_MARGIN` (where `CANVAS_MARGIN` is 40.0 px, leaving room for rulers drawn outside the page edge). The screen transform formula is:

```
screen = page_origin + pan + page_pt * zoom
```

This means the page origin is layout-derived each frame; any code that positions the page (fit, zoom anchoring, centring on a find hit) must go through `canvas_rect` and `to_screen`/`to_page` rather than assuming the canvas starts at the origin.

## Deferred fitting
Fitting a document to the canvas is deferred to the first painted frame. A fresh `UiState` has no `canvas_rect` yet, so `fit_page_to_canvas` returns false until the first frame completes and the rect is recorded. This is tracked via `UiState::pending_fit`, which is set when a document is installed and cleared after the fit runs on the first paint (issue #470).

## Rulers
The rulers (horizontal and vertical strips) are drawn just outside the page edge, outside the canvas clip rect. Their visibility is governed by the `ruler_visible(painter, base, vertical)` predicate: a ruler strip is drawn when `base` is past the clip rect's min corner on that axis, where `base` is the page's screen coordinate at the ruler's anchor line and the clip is read from the painter itself. The rulers are `RULER_W` (30 px) thick for the left ruler and `RULER_H` (18 px) thick for the top ruler. They are drawn only while the strip reaches into the canvas clip rect; when panned beyond the edge, the strips go off-clip and are hidden. This replaces the old assumption that the canvas begins at the origin. The predicate takes the `Painter` rather than a precomputed min coordinate deliberately: an earlier revision took the min as an `f32` and one call site passed `page_rect.min - RULER`, reducing the test to `base > base - RULER`, a tautology that could never hide a ruler. Because the clip is now the painter's own, no call site can derive it from `base`.

## Rendering
egui immediate mode. Canvas renders page rect, then all markups, selection handles, draft. Hit testing against page space.

## State management
- `History<Project>` holds snapshots (bounded 128) for undo/redo.
- `UiState` tracks selection, tool, inspector mode, camera (zoom/pan/origin), canvas size, hints/status, dirty flag.
- `DrawState` tracks in-progress drawing (Idle/Ink/Bounds/Segment/Path/Angle/Count).

## Measurements
`Page.scale` defines `units_per_point`. `Measurement { value_points, value, kind }`. `Markup::recompute_measurement(scale)` converts page-space lengths/areas to real units; angle/count treated separately. Radius = half diameter segment length.

## Persistence
Projects serialised to `.rubric.json` as pretty JSON via serde_json. Timestamps are `DateTime<Utc>` (chrono). UUIDs for entities.

## Error handling
`DataError` (thiserror) covers IO/serde/path issues. Domain logic returns `Option`/`Result` as appropriate; avoid panics.

## Concurrency
Single-threaded UI + sync domain logic. No async needed for slice 1.

## Test strategy
Headless unit tests: geometry, measurements, hit testing, serialization roundtrips. Integration test `tests/domain_tests.rs` covers project/document lifecycle and persistence.
