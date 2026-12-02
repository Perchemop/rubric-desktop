//! Export/Print job types — pure domain layer for off-thread rasterization.
//!
//! Mirrors the `RenderJob`/`RenderOutcome` pattern but for page-image export
//! and print rasterization so the UI thread never blocks on PNG generation
//! or print spooling. The heavy payload (project snapshot + UI state) travels
//! in the worker envelope, not here: jobs stay small and serialisable.

use serde::{Deserialize, Serialize};

/// What the job does with the rasterized page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportPrintKind {
    /// Export page as PNG bytes; the worker writes `output_path`.
    ExportPng,
    /// Send page to the system print dialog (temp PNG + platform spooler).
    Print,
}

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
    /// Destination path (ExportPng only; empty for Print).
    pub output_path: String,
}

impl ExportPrintJob {
    pub fn export_png(job_id: u64, page_index: usize, output_path: impl Into<String>) -> Self {
        Self {
            job_id,
            page_index,
            kind: ExportPrintKind::ExportPng,
            output_path: output_path.into(),
        }
    }

    pub fn print(job_id: u64, page_index: usize) -> Self {
        Self {
            job_id,
            page_index,
            kind: ExportPrintKind::Print,
            output_path: String::new(),
        }
    }
}

/// Result of an export/print job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPrintOutcome {
    pub job_id: u64,
    pub result: Result<ExportPrintSuccess, ExportPrintError>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportPrintSuccess {
    /// Destination the artefact landed at (export path, or the temp PNG for
    /// print — removed after spooling).
    pub path: String,
    pub page_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportPrintError {
    PageNotFound,
    RasterizationFailed(String),
    PrintDialogFailed(String),
    WriteFailed(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_serde_roundtrip() {
        let job = ExportPrintJob::export_png(42, 0, "/tmp/page.png");
        let s = serde_json::to_string(&job).unwrap();
        let job2: ExportPrintJob = serde_json::from_str(&s).unwrap();
        assert_eq!(job.job_id, job2.job_id);
        assert_eq!(job.page_index, job2.page_index);
        assert_eq!(job.output_path, job2.output_path);
    }

    #[test]
    fn outcome_serde_roundtrip() {
        let out = ExportPrintOutcome {
            job_id: 1,
            result: Ok(ExportPrintSuccess {
                path: "/tmp/page.png".into(),
                page_index: 0,
            }),
        };
        let s = serde_json::to_string(&out).unwrap();
        let out2: ExportPrintOutcome = serde_json::from_str(&s).unwrap();
        assert_eq!(out.job_id, out2.job_id);
        assert_eq!(out.result, out2.result);
    }

    #[test]
    fn error_serde_roundtrip() {
        let err = ExportPrintError::RasterizationFailed("boom".into());
        let s = serde_json::to_string(&err).unwrap();
        let err2: ExportPrintError = serde_json::from_str(&s).unwrap();
        assert_eq!(err, err2);
    }
}
