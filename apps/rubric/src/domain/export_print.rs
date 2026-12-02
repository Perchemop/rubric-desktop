//! Export/Print job types — pure domain layer for off-thread rasterization.
//!
//! Mirrors the `RenderJob`/`RenderOutcome` pattern but for page-image export
//! and print rasterization so the UI thread never blocks on PNG generation
//! or print spooling.

use crate::{Markup, Pt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A request to export one page as an image (PNG) or send one page to the
/// system print dialog. The UI enqueues this and the worker runs on a
/// background thread; the UI thread only polls `try_drain()` for outcomes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportPrintJob {
    /// Stable ID to correlate request ↔ outcome in the UI.
    pub job_id: u64,
    /// Which page (0-indexed).
    pub page_index: usize,
    /// What to do with the rasterized page.
    pub kind: ExportPrintKind,
    /// DPI for the rasterization (export) or print spooling.
    pub dpi: u32,
    /// Which markups to include (None = all visible on that page).
    pub markup_ids: Option<BTreeSet<usize>>,
    /// Whether to include the page background (PDF page content).
    pub include_background: bool,
    /// Whether to include grid/rulers/backdrop (export only; print uses OS spooler).
    pub include_overlays: bool,
}

impl ExportPrintJob {
    pub fn export_png(job_id: u64, page_index: usize, dpi: u32) -> Self {
        Self {
            job_id,
            page_index,
            kind: ExportPrintKind::ExportPng,
            dpi,
            markup_ids: None,
            include_background: true,
            include_overlays: false,
        }
    }

    pub fn print(job_id: u64, page_index: usize, dpi: u32) -> Self {
        Self {
            job_id,
            page_index,
            kind: ExportPrintKind::Print,
            dpi,
            markup_ids: None,
            include_background: true,
            include_overlays: false,
        }
    }
}

/// What the job produces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExportPrintKind {
    /// Export page as PNG bytes (UI writes to disk).
    ExportPng,
    /// Send page to system print dialog (UI calls platform print API).
    Print,
}

/// Result of an export/print job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportPrintOutcome {
    pub job_id: u64,
    pub result: Result<ExportPrintSuccess, ExportPrintError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportPrintSuccess {
    pub png_bytes: Option<Vec<u8>>, // present for ExportPng
    pub page_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExportPrintError {
    PageNotFound,
    RasterizationFailed(String),
    PrintDialogFailed(String),
    Cancelled,
}

/// Channel state shared between UI and worker.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ExportPrintQueueState {
    /// Next job ID to assign.
    pub next_job_id: u64,
    /// Jobs waiting to be picked up by the worker.
    pub pending: Vec<ExportPrintJob>,
    /// Outcomes ready for the UI to drain.
    pub ready: Vec<ExportPrintOutcome>,
}

impl ExportPrintQueueState {
    pub fn push(&mut self, mut job: ExportPrintJob) -> u64 {
        job.job_id = self.next_job_id;
        self.next_job_id += 1;
        let id = job.job_id;
        self.pending.push(job);
        id
    }

    pub fn take_pending(&mut self) -> Vec<ExportPrintJob> {
        std::mem::take(&mut self.pending)
    }

    pub fn push_outcome(&mut self, outcome: ExportPrintOutcome) {
        self.ready.push(outcome);
    }

    pub fn drain_ready(&mut self) -> Vec<ExportPrintOutcome> {
        std::mem::take(&mut self.ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_serde_roundtrip() {
        let job = ExportPrintJob::export_png(42, 0, 150);
        let s = serde_json::to_string(&job).unwrap();
        let job2: ExportPrintJob = serde_json::from_str(&s).unwrap();
        assert_eq!(job.job_id, job2.job_id);
        assert_eq!(job.page_index, job2.page_index);
    }

    #[test]
    fn outcome_serde_roundtrip() {
        let out = ExportPrintOutcome {
            job_id: 1,
            result: Ok(ExportPrintSuccess {
                png_bytes: Some(vec![1, 2, 3]),
                page_index: 0,
            }),
        };
        let s = serde_json::to_string(&out).unwrap();
        let out2: ExportPrintOutcome = serde_json::from_str(&s).unwrap();
        assert_eq!(out.job_id, out2.job_id);
    }

    #[test]
    fn queue_state_push_and_drain() {
        let mut q = ExportPrintQueueState::default();
        let id1 = q.push(ExportPrintJob::export_png(0, 0, 150));
        let id2 = q.push(ExportPrintJob::print(0, 1, 300));
        assert_eq!(id1, 0);
        assert_eq!(id2, 1);
        let pending = q.take_pending();
        assert_eq!(pending.len(), 2);
        q.push_outcome(ExportPrintOutcome {
            job_id: 0,
            result: Ok(ExportPrintSuccess {
                png_bytes: Some(vec![]),
                page_index: 0,
            }),
        });
        let ready = q.drain_ready();
        assert_eq!(ready.len(), 1);
    }
}
