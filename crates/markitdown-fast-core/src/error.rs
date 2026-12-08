use std::path::PathBuf;
use thiserror::Error;

/// Errors returned by `markitdown-fast-core`.
#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("file not found: {0}")]
    FileNotFound(PathBuf),

    #[error("unsupported file format: {0}")]
    UnsupportedFormat(String),

    #[error("failed to parse {format}: {message}")]
    ParseError {
        format: &'static str,
        message: String,
    },

    #[error("invalid UTF-8 data: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("archive safety limit exceeded: {0}")]
    ArchiveLimit(String),
}

pub type Result<T> = std::result::Result<T, Error>;
