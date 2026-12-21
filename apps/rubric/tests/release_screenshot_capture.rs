//! Release-note screenshot capture (v0.8.9 tooling lane).
//!
//! Standalone capture of the Export Report dialog for embedding in GitHub
//! release notes. Ignored by default so normal CI/kittest runs never execute
//! it; run explicitly with `scripts/release-screenshots.sh` (or
//! `cargo test -p rubric --test release_screenshot_capture -- --ignored --nocapture`).
//!
//! Output: PNGs under `RUBRIC_SCREENSHOT_DIR` (default
//! `scripts/release-screenshots/`). This is an artifact capture, NOT a
//! snapshot gate: no baseline comparison happens here.

use std::path::PathBuf;

use egui_kittest::kittest::Queryable as _;
use rubric::domain::{Document, Markup, MarkupGeometry, MarkupKind, Page, Rect};
use rubric::RubricApp;

/// Resolve the output directory from the environment, defaulting to
/// `scripts/release-screenshots/` relative to the repo root (two levels up
/// from this file, matching how the release script sets the variable).
fn screenshot_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RUBRIC_SCREENSHOT_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    // Fall back to the repo-relative default used by the shell script.
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("..")
        .join("..")
        .join("scripts")
        .join("release-screenshots")
}

/// Build a small review project (two markups on an A4 page) so the Export
/// Report dialog has real content to show. ASCII-only labels: the bundled
/// fonts lack non-ASCII glyphs and kittest panics on missing glyphs.
fn review_project() -> rubric::Project {
    let mut doc = Document::empty("Plan Set A");
    doc.add_page(Page::a4(1));
    doc.add_markup(Markup::new(
        0,
        MarkupKind::Rectangle,
        MarkupGeometry::Bounds(Rect::new(80.0, 60.0, 240.0, 140.0)),
        "Alice",
    ));
    doc.add_markup(Markup::new(
        0,
        MarkupKind::Ellipse,
        MarkupGeometry::Bounds(Rect::new(300.0, 200.0, 120.0, 90.0)),
        "Bob",
    ));
    let mut project = rubric::Project::new("Release Screenshot Project");
    project.documents = vec![doc];
    project
}

/// Open the Export Report dialog state exactly like the toolbar "report"
/// command does in `RubricApp::execute_toolbar_command` (the field and the
/// command path are `pub(crate)`, so the opener is mirrored here for the
/// out-of-crate integration test).
fn open_export_report_dialog(app: &mut RubricApp) {
    let project = app.current_project_name_and_markup_count();
    let Some((project_title, total_markups)) = project else {
        panic!("a project must be installed before the export dialog opens");
    };
    app.arm_release_export_report_dialog(project_title, total_markups);
}

#[ignore]
#[test]
fn capture_release_feature_export_report() {
    let ctx = egui::Context::default();
    let mut app = rubric::RubricApp::new_headless(&ctx, None);

    // Install the fixture project so the dialog has markups to summarize.
    let project = review_project();
    app.install_release_screenshot_project(project);

    // Open the Export Report dialog state.
    open_export_report_dialog(&mut app);

    // Build the harness over the real shell exactly like the kittest tests
    // in src/ui/app.rs (logic pass, then paint pass with the root Ui).
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1100.0, 720.0))
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui(|ui| {
            app.run_logic(ui.ctx());
            app.draw_ui(ui);
        });
    harness.run_steps(2);

    // The dialog must actually be up before we capture it.
    assert!(
        harness
            .query_all(egui_kittest::kittest::By::new().label("Export Report"))
            .next()
            .is_some(),
        "Export Report dialog must be visible in the captured frame"
    );
    // Let hover/cursor state settle so the capture is not mid-interaction.
    harness.remove_cursor();
    harness.run_steps(1);

    // Render the current frame with the harness renderer (wgpu software
    // path, same as snapshot tests) and write it as a PNG. This uses the
    // 0.38 `Harness::render()` API, which returns the rendered RgbaImage
    // without any baseline comparison.
    let image = harness
        .render()
        .expect("harness render must succeed for screenshot capture");

    let dir = screenshot_dir();
    std::fs::create_dir_all(&dir).expect("screenshot output dir must be creatable");
    let path = dir.join("release-feature-export-report.png");
    image
        .save(&path)
        .expect("writing the release screenshot PNG must succeed");
    println!("release screenshot written: {}", path.display());
}
