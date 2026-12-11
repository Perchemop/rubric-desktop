# CPUI Migration Plan

## Overview
Migrate Rubric from egui/eframe to cpui. This is a major rewrite of the entire UI layer (~42 files, ~190K LOC).

## Current State (v0.7.0)
- **Framework**: egui 0.37 + eframe 0.37
- **UI files**: 42 files in `apps/rubric/src/ui/`
- **Domain**: 36 files (pure, serializable - unchanged)
- **Data**: 14 files (PDF rendering, persistence - largely unchanged)
- **Architecture**: `RubricApp` implements `eframe::App`, `ui()` method draws everything

## Target State
- **Framework**: cpui 0.1.4 (CPU-rendered, no GPU dependency)
- **Architecture**: `RubricApp` implements `cpui::App`, `ui(&mut Ui)` method
- **Window management**: cpui's `Options` + `cpui::run()`
- **Theming**: cpui's built-in theming (light/dark, accent colors, fonts)

## Migration Strategy: Incremental Vertical Slices

### Phase 0: Foundation (PR 1) — THIS PR
- [ ] Update `rust-toolchain.toml` to pin 1.89+ (cpui requirement)
- [ ] Update `apps/rubric/Cargo.toml`: replace egui/eframe with cpui
- [ ] Create minimal `main.rs` with `cpui::run()` and empty `App` impl
- [ ] Verify CI builds (fmt, clippy, test)

### Phase 1: App Shell & Window (PR 2)
- [ ] Window title, size, min size, icon via `cpui::Options`
- [ ] Basic app structure: `struct RubricApp { ... }` with `cpui::App` impl
- [ ] Menu bar (cpui has menu support)
- [ ] Theme setup (light/dark, accent color matching current Rubric theme)

### Phase 2: Layout System (PR 3)
- [ ] Port panel docking/splitting system (`domain/panel.rs` → cpui layout)
- [ ] Panel Access Bar (Ctrl+1..7)
- [ ] Floating panels
- [ ] Split wheel overlay

### Phase 3: Canvas (PR 4-5)
- [ ] PDF page rendering (cpui `Bitmap` + `canvas` widget)
- [ ] Pan/zoom (mouse + keyboard)
- [ ] Markup rendering (lines, shapes, text, measurements)
- [ ] Hit testing & selection
- [ ] Marquee selection, multi-select

### Phase 4: Inspector Panel (PR 6)
- [ ] Property editors (color, stroke, fill, font, etc.)
- [ ] Layer management
- [ ] Comments panel
- [ ] Measurements panel

### Phase 5: Markups List (PR 7)
- [ ] Virtualized list (cpui `ScrollArea` + viewport culling)
- [ ] Filters, sorts, grouping
- [ ] Inline editing (status, etc.)

### Phase 6: Tool Chest & Toolbar (PR 8)
- [ ] Tool chest panel (style presets)
- [ ] Top toolbar customization dialog
- [ ] Quick Access Area

### Phase 7: Dialogs & Menus (PR 9)
- [ ] File dialogs (rfd works with cpui)
- [ ] Profile manager, save profile
- [ ] Print/export dialogs
- [ ] Keyboard shortcuts dialog

### Phase 8: Remaining Features (PR 10+)
- [ ] Quantities panel (takeoff)
- [ ] Bates numbering overlay
- [ ] Pages sidebar (thumbnails)
- [ ] Minimap
- [ ] Accessibility (cpui uses AccessKit)
- [ ] Crash report dialog
- [ ] Update check dialog
- [ ] Auto-save status
- [ ] Preferences (UI scale, high contrast, etc.)

## Key Differences: egui → cpui

| egui | cpui |
|------|------|
| `eframe::run_native()` | `cpui::run()` |
| `egui::Context` | `cpui::Ui` |
| `egui::ViewportBuilder` | `cpui::Options` |
| `ui.add(egui::Button::new(...))` | `ui.button(...).clicked()` |
| `ui.horizontal()` / `ui.vertical()` | `ui.row()` / `ui.column()` |
| `egui::ScrollArea` | `ui.scroll()` |
| `egui::Window` | `ui.popover()` / `ui.dialog()` |
| `egui::ComboBox` | `ui.select()` |
| `egui::Slider` | `ui.slider()` |
| `egui::Color32` | `cpui::Color` |
| `egui::Vec2` / `Pos2` | `cpui::Vec2` / `cpui::Point` |
| `egui::Rect` | `cpui::Rect` |
| `egui::FontId` | cpui theme fonts + `ui.text(...).mono()` |
| `egui_extras::install_image_loaders` | `cpui::Bitmap::from_png/jpeg` (features) |

## Theming Migration
Current Rubric theme (`ui/theme.rs`) → cpui `Theme`:
- Accent color: `#16a34a` (green) → `Theme::with_accent()`
- Dark/light: `Appearance::Dark` / `Appearance::Light`
- Font sizes: cpui defaults (13/14 body) → `Theme::with_font_size()`
- Radius: `Theme::with_radius()`
- Compact mode: `Theme::compact()` for dense panels

## Domain Layer
**Unchanged** — pure Rust, serializable, no UI dependencies. This is the key advantage of the current architecture.

## Data Layer
**Mostly unchanged** — PDF rendering, persistence, preferences. Only the PDF rasterization output changes from `egui::TextureHandle` to `cpui::Bitmap`.

## Testing
- Unit tests (domain) → unchanged
- Headless UI tests: cpui has `cpui::test` module? Need to investigate
- Visual regression: cpui can render offscreen to `Bitmap` for snapshot testing

## CI Impact
- No GPU needed (cpui is CPU-rendered) → simpler CI
- `cargo test` still runs in CI
- Release builds: smaller binaries, no wgpu dependency

## Risks & Mitigations
| Risk | Mitigation |
|------|------------|
| cpui 0.1.x is early (breaking changes) | Pin exact version; vendor if needed |
| Missing widgets (table, tree, etc.) | Build custom from primitives; cpui is extensible |
| PDF rendering performance | cpui CPU rendering is fast; test with large PDFs |
| Accessibility | cpui uses AccessKit natively |
| Text shaping (complex scripts) | cpui `i18n` feature + `word-break` feature |

## Rollback Plan
- Keep egui code in git history
- Feature flag `egui` in Cargo.toml for emergency fallback
- Each PR is independently revertible

## Success Criteria
- [ ] All 57 feature IDs work identically
- [ ] CI green (fmt, clippy, tests, release build)
- [ ] Primary platform (Linux aarch64) launches and runs
- [ ] Memory usage ≤ egui baseline
- [ ] No regressions in domain tests
- [ ] Accessibility audit passes