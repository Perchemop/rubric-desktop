#[test]
    fn tags_are_reduced_to_safe_path_components() {
        assert_eq!(sanitize_update_tag("v0.7.1"), "v0.7.1");
        assert_eq!(sanitize_update_tag("release/v1"), "release_v1");
        assert_eq!(sanitize_update_tag(".."), "untagged");
        assert_eq!(sanitize_update_tag(""), "untagged");
    }
}

#[cfg(test)]
mod export_worker_tests {
    //! Unit tests for the export worker thread infrastructure.
    //!
    //! Covers three core behaviours:
    //! 1. Worker success - completes export and returns Ok
    //! 2. Worker cancellation - respects cancellation flag at page boundary
    //! 3. Progress emission - sends ExportProgress for each page

    use super::*;
    use crate::data::error::{DataError, ExportProgress};
    use crate::domain::markup::Markup;
    use crate::domain::bates::BatesConfig;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use crossbeam::channel::{bounded, Receiver};

    /// Create a minimal valid PDF in memory (1 page, empty).
    fn fixture_pdf() -> Vec<u8> {
        let content = "";
        let content_len = content.len();
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                 /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {content_len} >>\nstream\n{content}\nendstream"),
        ];
        pdf_bytes_from_objects(&objects)
    }

    /// Serialise numbered objects into a valid PDF byte stream.
    fn pdf_bytes_from_objects(objects: &[String]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"%PDF-1.4\n");

        let mut offsets = Vec::with_capacity(objects.len());
        for (index, body) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", index + 1, body).as_bytes());
        }

        let xref_offset = bytes.len();
        bytes.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        bytes.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );

        bytes
    }

    /// Write fixture PDF to temp file.
    fn write_fixture_pdf() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rubric_export_worker_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::write(&path, fixture_pdf()).expect("write fixture PDF");
        path
    }

    #[test]
    fn export_worker_success() {
        let pdf_path = write_fixture_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_export_out_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (progress_tx, progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));

        // Run export_worker directly (not spawned) for unit test
        let result = RubricApp::export_worker(
            pdf_path.clone(),
            vec![0], // page indices
            vec![],  // no markups
            BatesConfig::default(),
            output_path.clone(),
            progress_tx,
            cancel_flag,
        );

        // Should succeed
        assert!(result.is_ok(), "export_worker failed: {:?}", result.err());

        // Output file should exist
        assert!(output_path.exists(), "output PDF not created");

        // Should have received exactly 1 progress update (page 0 of 1)
        let mut progress_count = 0;
        while let Ok(progress) = progress_rx.try_recv() {
            progress_count += 1;
            assert_eq!(progress.page, 0);
            assert_eq!(progress.total, 1);
        }
        assert_eq!(progress_count, 1, "expected 1 progress update, got {}", progress_count);

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
        let _ = fs::remove_file(&output_path);
    }

    #[test]
    fn export_worker_cancel() {
        let pdf_path = write_fixture_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_export_out_cancel_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (progress_tx, _progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag_for_set = cancel_flag.clone();

        // Set cancel flag immediately (before worker runs)
        cancel_flag_for_set.store(true, Ordering::Relaxed);

        let result = RubricApp::export_worker(
            pdf_path.clone(),
            vec![0, 1, 2], // 3 pages
            vec![],
            BatesConfig::default(),
            output_path.clone(),
            progress_tx,
            cancel_flag,
        );

        // Should return Cancelled error
        assert!(matches!(result, Err(DataError::Cancelled)), "expected Cancelled, got {:?}", result);

        // Output file should NOT exist (cleaned up on cancel)
        assert!(!output_path.exists(), "output PDF should not exist after cancellation");

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
    }

    #[test]
    fn export_worker_cancel_at_page_boundary() {
        // Test that cancellation is checked at page boundary (not mid-page)
        let pdf_path = write_fixture_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_export_out_cancel2_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (progress_tx, progress_rx) = bounded(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel_flag_for_set = cancel_flag.clone();

        // Spawn worker in a thread so we can set cancel after first page
        let handle = std::thread::spawn(move || {
            RubricApp::export_worker(
                pdf_path.clone(),
                vec![0, 1], // 2 pages
                vec![],
                BatesConfig::default(),
                output_path.clone(),
                progress_tx,
                cancel_flag,
            )
        });

        // Wait for first progress update, then cancel
        let first_progress = progress_rx.recv().expect("should receive first progress");
        assert_eq!(first_progress.page, 0);
        assert_eq!(first_progress.total, 2);
        
        // Now cancel - worker should stop at next page boundary
        cancel_flag_for_set.store(true, Ordering::Relaxed);

        let result = handle.join().expect("thread panicked");
        assert!(matches!(result, Err(DataError::Cancelled)), "expected Cancelled, got {:?}", result);

        // Should not receive second progress update
        assert!(progress_rx.try_recv().is_err(), "should not receive progress after cancel");

        // Output file should NOT exist (cleaned up on cancel)
        assert!(!output_path.exists(), "output PDF should not exist after cancellation");

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
    }

    #[test]
    fn spawn_export_worker_progress_emission() {
        let pdf_path = write_fixture_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_spawn_out_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        // Spawn the worker using the public wrapper
        let (handle, progress_rx, cancel_flag) = RubricApp::spawn_export_worker(
            pdf_path.clone(),
            vec![0, 1], // 2 pages
            vec![],
            BatesConfig::default(),
            output_path.clone(),
        );

        // Collect progress updates
        let mut progress_updates = Vec::new();
        for progress in progress_rx.iter() {
            progress_updates.push(progress);
        }

        // Wait for completion
        let result = handle.join().expect("thread panicked");
        assert!(result.is_ok(), "spawn_export_worker failed: {:?}", result.err());

        // Should have exactly 2 progress updates (page 0 and page 1 of 2)
        assert_eq!(progress_updates.len(), 2, "expected 2 progress updates, got {}", progress_updates.len());
        assert_eq!(progress_updates[0].page, 0);
        assert_eq!(progress_updates[0].total, 2);
        assert_eq!(progress_updates[1].page, 1);
        assert_eq!(progress_updates[1].total, 2);

        // Output file should exist
        assert!(output_path.exists(), "output PDF not created");

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
        let _ = fs::remove_file(&output_path);
    }

    #[test]
    fn spawn_export_worker_cancel() {
        let pdf_path = write_fixture_pdf();
        let output_path = std::env::temp_dir().join(format!(
            "rubric_spawn_out_cancel_{}_{:?}.pdf",
            std::process::id(),
            std::thread::current().id()
        ));

        let (handle, _progress_rx, cancel_flag) = RubricApp::spawn_export_worker(
            pdf_path.clone(),
            vec![0, 1, 2], // 3 pages
            vec![],
            BatesConfig::default(),
            output_path.clone(),
        );

        // Cancel immediately
        cancel_flag.store(true, Ordering::Relaxed);

        let result = handle.join().expect("thread panicked");
        assert!(matches!(result, Err(DataError::Cancelled)), "expected Cancelled, got {:?}", result);

        // Output file should NOT exist
        assert!(!output_path.exists(), "output PDF should not exist after cancellation");

        // Cleanup
        let _ = fs::remove_file(&pdf_path);
    }
}