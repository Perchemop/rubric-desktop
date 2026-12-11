//! Domain error types for export operations.
//!
//! These live in the domain layer so that the data layer can return
//! domain-typed errors without depending on data-layer error types.
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Invalid path: {0}")]
    Path(String),

    #[error("Export failed: {0}")]
    ExportFailed(String),
}

impl From<ExportError> for crate::data::error::DataError {
    fn from(e: ExportError) -> Self {
        match e {
            ExportError::Io(e) => crate::data::error::DataError::Io(e),
            ExportError::Serde(e) => crate::data::error::DataError::Serde(e),
            ExportError::Path(s) => crate::data::error::DataError::Path(s),
            ExportError::ExportFailed(s) => crate::data::error::DataError::Pdf(s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_error_from_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "test");
        let export_err: ExportError = io_err.into();
        assert!(matches!(export_err, ExportError::Io(_)));
    }

    #[test]
    fn export_error_converts_to_data_error() {
        let export_err = ExportError::ExportFailed("test".to_string());
        let data_err: crate::data::error::DataError = export_err.into();
        assert!(matches!(data_err, crate::data::error::DataError::Pdf(_)));
    }
}
