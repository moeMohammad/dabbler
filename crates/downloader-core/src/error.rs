use thiserror::Error;

/// Structured error taxonomy for `downloader-core`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("{0}")]
    InvalidUrl(String),

    #[error("{0}")]
    InvalidOptions(String),

    #[error("{0}")]
    OutputDirectoryUnavailable(String),

    #[error("{0}")]
    SidecarMissing(String),

    #[error("{0}")]
    SidecarCorrupt(String),

    #[error("{0}")]
    SidecarUpdateBlocked(String),

    #[error("{0}")]
    SidecarUpdateFailed(String),

    #[error("{0}")]
    AppUpdateBlocked(String),

    #[error("{0}")]
    AppUpdateFailed(String),

    #[error("{0}")]
    JobNotFound(String),

    #[error("{0}")]
    CookieDatabaseLocked(String),

    #[error("{0}")]
    CookieDecryptionFailed(String),

    #[error("{message}")]
    ExtractorFailed {
        message: String,
        hint: Option<String>,
    },

    #[error("Download cancelled")]
    Cancelled,

    #[error("{0}")]
    Storage(String),

    #[error("{0}")]
    InternalIo(String),
}
