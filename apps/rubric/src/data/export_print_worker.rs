//! Export/Print worker — background thread for page-image export and print
//! rasterization (UI audit P1-2: move heavy work off the UI thread).
//!
//! Pattern mirrors `RenderWorker`: one long-lived thread, the UI submits
//! requests and drains outcomes each frame. The heavy state (project
//! snapshot + UI state) is cloned into the request envelope at submit time,
//! so the worker never touches live UI state and the UI never blocks.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use eframe::egui::TextureHandle;

use crate::data::print::print_image;
use crate::data::render::render_page_to_png_bytes;
use crate::domain::export_print::{
    ExportPrintError, ExportPrintJob, ExportPrintKind, ExportPrintOutcome, ExportPrintSuccess,
};
use crate::domain::geom::Pt;
use crate::domain::Project;
use crate::domain::session::{DrawState, UiState};

/// Everything the worker needs to rasterize one page: the small job plus a
/// cloned snapshot of the state `render_page_to_png_bytes` reads. Cloning at
/// submit keeps the worker off live UI state entirely. `pub(crate)`: the
/// envelope carries `pub(crate)` UI types (`UiState`, `DrawState`), so it
/// must not be reachable at the crate's public surface.
pub(crate) struct ExportPrintRequest {
    pub(crate) job: ExportPrintJob,
    pub(crate) project: Project,
    pub(crate) ui_state: UiState,
    pub(crate) draw_state: DrawState,
}

/// Worker handle the UI owns: submit requests, drain outcomes each frame.
pub(crate) struct ExportPrintWorker {
    jobs: Sender<ExportPrintRequest>,
    results: Receiver<ExportPrintOutcome>,
}

impl ExportPrintWorker {
    /// Spawn the worker thread. `ctx` is cloned for repaint wakes.
    pub(crate) fn spawn(ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        let (jobs, job_rx) = mpsc::channel::<ExportPrintRequest>();
        let (result_tx, results) = mpsc::channel::<ExportPrintOutcome>();

        thread::spawn(move || {
            // Blocking receive; when every sender drops the channel
            // disconnects and the loop ends instead of busy-spinning.
            while let Ok(req) = job_rx.recv() {
                let outcome = run_request(&req);
                let _ = result_tx.send(outcome);
                // Wake the UI so it picks up the result on the next frame.
                ctx.request_repaint();
            }
        });

        Self { jobs, results }
    }

    /// UI -> worker: enqueue an export/print request.
    pub(crate) fn submit(&self, request: ExportPrintRequest) {
        let _ = self.jobs.send(request);
    }

    /// Non-blocking drain: completed outcomes since the last call.
    pub(crate) fn try_drain(&self) -> Vec<ExportPrintOutcome> {
        let mut collected = Vec::new();
        while let Ok(outcome) = self.results.try_recv() {
            collected.push(outcome);
        }
        collected
    }
}

/// Process one request end to end on the worker thread, mapping every
/// failure to an honest `ExportPrintError` so the UI can report it.
fn run_request(req: &ExportPrintRequest) -> ExportPrintOutcome {
    let result = match req.job.kind {
        ExportPrintKind::ExportPng => export_png(req),
        ExportPrintKind::Print => print(req),
    };
    ExportPrintOutcome {
        job_id: req.job.job_id,
        result,
    }
}

/// Rasterize the requested page and write the PNG to the job's output path.
fn export_png(req: &ExportPrintRequest) -> Result<ExportPrintSuccess, ExportPrintError> {
    let mut project = req.project.clone();
    let mut page_textures: HashMap<String, TextureHandle> = HashMap::new();
    let mut failed_page_textures: HashSet<String> = HashSet::new();
    let mut bg_error: Option<String> = None;
    let mut last_page_pos: Option<Pt> = None;

    // The rasterizer pins its own DPI and draws `ui_state.current_page`, so
    // point the snapshot at the job's page before rendering.
    let mut ui_state = req.ui_state.clone();
    ui_state.current_page = req.job.page_index;

    let bytes = render_page_to_png_bytes(
        &mut project,
        &ui_state,
        &req.draw_state,
        &mut page_textures,
        &mut failed_page_textures,
        &mut bg_error,
        &mut last_page_pos,
    )
    .map_err(|e| ExportPrintError::RasterizationFailed(e.to_string()))?;

    let path = if req.job.output_path.is_empty() {
        std::env::temp_dir().join(format!("rubric-export-page-{}.png", req.job.page_index))
    } else {
        std::path::PathBuf::from(&req.job.output_path)
    };
    std::fs::write(&path, &bytes).map_err(|e| ExportPrintError::WriteFailed(e.to_string()))?;

    Ok(ExportPrintSuccess {
        path: path.display().to_string(),
        page_index: req.job.page_index,
    })
}

/// Rasterize the requested page, spool it through the platform print
/// command, then remove the temporary PNG regardless of the outcome.
fn print(req: &ExportPrintRequest) -> Result<ExportPrintSuccess, ExportPrintError> {
    let mut project = req.project.clone();
    let mut page_textures: HashMap<String, TextureHandle> = HashMap::new();
    let mut failed_page_textures: HashSet<String> = HashSet::new();
    let mut bg_error: Option<String> = None;
    let mut last_page_pos: Option<Pt> = None;

    let mut ui_state = req.ui_state.clone();
    ui_state.current_page = req.job.page_index;

    let bytes = render_page_to_png_bytes(
        &mut project,
        &ui_state,
        &req.draw_state,
        &mut page_textures,
        &mut failed_page_textures,
        &mut bg_error,
        &mut last_page_pos,
    )
    .map_err(|e| ExportPrintError::RasterizationFailed(e.to_string()))?;

    let temp_path = std::env::temp_dir().join(format!("rubric_print_{}.png", uuid::Uuid::new_v4()));
    std::fs::write(&temp_path, &bytes).map_err(|e| ExportPrintError::WriteFailed(e.to_string()))?;
    let result = print_image(&temp_path);
    // Don't leak the temporary PNG, regardless of print outcome.
    let _ = std::fs::remove_file(&temp_path);
    result.map_err(|e| ExportPrintError::PrintDialogFailed(e.to_string()))?;

    Ok(ExportPrintSuccess {
        path: temp_path.display().to_string(),
        page_index: req.job.page_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worker handle is Send + Sync (it only owns channel ends), which
    /// is what lets the UI hold it in a field and call it from any frame.
    #[test]
    fn worker_handle_is_send() {
        fn assert_send<T: Send>() {}
        assert_send::<ExportPrintWorker>();
    }

    /// End-to-end headless export: a blank one-page project rasterizes and
    /// the PNG lands at the requested output path with non-zero bytes.
    /// (`Project::new` creates one blank A4 page — no PDFium needed.)
    #[test]
    fn export_request_writes_png_to_output_path() {
        // Unique per-run scratch dir (std-only; no tempfile dev-dep needed).
        let dir = std::env::temp_dir().join(format!("rubric-worker-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let out_path = dir.join("page.png");

        let req = ExportPrintRequest {
            job: ExportPrintJob::export_png(1, 0, out_path.display().to_string()),
            project: crate::domain::Project::new("Worker test"),
            ui_state: UiState::default(),
            draw_state: DrawState::Idle,
        };
        let outcome = run_request(&req);

        let success = outcome
            .result
            .expect("blank-page export must succeed headlessly");
        assert_eq!(success.page_index, 0);
        assert_eq!(
            std::path::Path::new(&success.path),
            out_path.as_path(),
            "the artefact lands at the requested output path"
        );
        let bytes = std::fs::read(&out_path).expect("exported PNG exists");
        assert!(!bytes.is_empty(), "the exported PNG is non-empty");
        assert_eq!(
            &bytes[..8],
            b"\x89PNG\r\n\x1a\n",
            "the artefact is a real PNG (magic bytes)"
        );

        // Clean the scratch dir regardless of assertion outcome above
        // (best-effort; a leftover only pollutes the OS temp dir).
        let _ = std::fs::remove_dir_all(&dir);
    }
}
