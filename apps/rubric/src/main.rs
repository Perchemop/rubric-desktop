//! Binary entry point: launches the cpui app.

use cpui::{App, Options, Result, Ui};
use rubric::ui::icons::load_icon_bitmap;
use rubric::ui::RubricApp;

fn main() -> Result {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .compact()
        .init();

    // Crash reporting: capture a scrubbed report on panic
    crash_report::install_panic_hook(
        crash_report::Environment::capture(env!("CARGO_PKG_VERSION")),
        |report| {
            if let Err(e) = std::fs::write(crash_report_path(), report.to_json()) {
                tracing::error!("could not write crash report: {e}");
            }
        },
    );

    let options = Options::new("Rubric — PDF markup, review & measurement")
        .size(1280.0, 800.0)
        .min_size(900.0, 640.0)
        .icon(load_icon_bitmap())
        .appearance(cpui::Appearance::System)
        .themes(
            rubric::ui::theme::light_theme(),
            rubric::ui::theme::dark_theme(),
        );

    cpui::run(options, move || {
        // Pick up a crash report parked by a previous run
        let parked_crash = std::fs::read_to_string(crash_report_path())
            .ok()
            .and_then(|json| serde_json::from_str::<crash_report::CrashReport>(&json).ok());
        if parked_crash.is_some() {
            let _ = std::fs::remove_file(crash_report_path());
        }
        RubricApp::new(parked_crash)
    })
}

/// Where an unhandled crash report is parked for review on the next launch.
pub fn crash_report_path() -> std::path::PathBuf {
    if let Some(dir) = directories::ProjectDirs::from("", "", "rubric") {
        return dir.config_dir().join("crash-report.json");
    }
    std::env::temp_dir().join("rubric-crash-report.json")
}
