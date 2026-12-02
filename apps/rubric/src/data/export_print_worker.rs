//! Export/Print worker — background thread for page-image export and print
//! rasterization. Mirrors the `RenderWorker` pattern.

use crate::data::{print_image, render_page_to_png_bytes};
use crate::domain::export_print::{
    ExportPrintError, ExportPrintJob, ExportPrintOutcome, ExportPrintSuccess,
};
use crate::domain::Project;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

/// Opaque handle the UI owns; it can submit jobs and drain outcomes.
pub struct ExportPrintWorker {
    sender: Sender<ExportPrintJob>,
    results: Receiver<ExportPrintOutcome>,
    // The worker thread is joined on drop.
    _handle: Option<thread::JoinHandle<()>>,
}

impl ExportPrintWorker {
    /// Spawn the worker. `project` is cloned for the worker thread; the UI
    /// must keep it in sync (the worker only reads it).
    /// Returns the worker and a receiver for outcomes.
    pub fn spawn(project: Project, ctx: &egui::Context) -> (Self, Receiver<ExportPrintOutcome>) {
        let (tx_job, rx_job) = mpsc::channel();
        let (tx_out, rx_out) = mpsc::channel();

        let project_clone = project.clone();
        let ctx = ctx.clone();
        let handle = thread::spawn(move || {
            Self::run_loop(project_clone, rx_job, tx_out, ctx);
        });

        let worker = Self {
            sender: tx_job,
            results: rx_out, // keep a clone for the UI to drain
            _handle: Some(handle),
        };
        (worker, rx_out)
    }

    /// Submit a job to the worker. Returns the assigned job_id.
    pub fn submit(&self, job: ExportPrintJob) -> u64 {
        let job_id = job.job_id;
        let _ = self.sender.send(job);
        job_id
    }

    /// Non-blocking drain: returns any completed outcomes since last call.
    /// The UI typically calls this each frame after enqueuing jobs.
    pub fn try_drain(&self) -> Vec<ExportPrintOutcome> {
        let mut collected = Vec::new();
        while let Ok(outcome) = self.results.try_recv() {
            collected.push(outcome);
        }
        collected
    }

    fn run_loop(
        project: Project,
        rx: Receiver<ExportPrintJob>,
        tx_out: Sender<ExportPrintOutcome>,
        ctx: egui::Context,
    ) {
        while let Ok(job) = rx.recv() {
            let outcome = match job.kind {
                crate::domain::export_print::ExportPrintKind::ExportPng => {
                    Self::do_export_png(&project, &job)
                }
                crate::domain::export_print::ExportPrintKind::Print => {
                    Self::do_print(&project, &job)
                }
            };
            let _ = tx_out.send(ExportPrintOutcome {
                job_id: job.job_id,
                result: outcome,
            });
            // Wake the UI so it picks up the result on the next frame.
            ctx.request_repaint();
        }
    }

    fn do_export_png(
        project: &Project,
        job: &crate::domain::export_print::ExportPrintJob,
    ) -> Result<ExportPrintSuccess, ExportPrintError> {
        use crate::data::render_page_to_png_bytes;
        let bytes = render_page_to_png_bytes(project, job.page_index, job.dpi)
            .map_err(|e| ExportPrintError::RasterizationFailed(e.to_string()))?;
        Ok(ExportPrintSuccess {
            png_bytes: Some(bytes),
            page_index: job.page_index,
        })
    }

    fn do_print(
        _project: &Project,
        _job: &crate::domain::export_print::ExportPrintJob,
    ) -> Result<ExportPrintSuccess, ExportPrintError> {
        // Print path: for now return an error (not yet implemented).
        // The UI will show "Print not yet supported" toast.
        Err(ExportPrintError::PrintDialogFailed(
            "Print worker not yet implemented".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::export_print::{ExportPrintJob, ExportPrintQueueState};
    use crate::domain::Project;

    #[test]
    fn worker_spawn_and_submit() {
        let project = Project::default();
        let (worker, _rx) = ExportPrintWorker::spawn(project);
        let mut q = ExportPrintQueueState::default();
        let id = q.push(ExportPrintJob::export_png(0, 0, 150));
        let _ = worker.submit(q.take_pending().pop().unwrap());
        assert_eq!(id, 0);
    }

    #[test]
    fn worker_serde_roundtrip() {
        // Just ensure types are serializable
        let job = ExportPrintJob::export_png(0, 0, 150);
        let _ = serde_json::to_string(&job).unwrap();
    }
}
