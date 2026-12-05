use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::units::format_size_binary;

/// Everything that can stop a benchmark.
#[derive(Debug)]
pub enum Error {
    /// The configuration is not valid (message says why).
    InvalidConfig(String),
    /// The target is not a folder that exists.
    InvalidTarget(PathBuf),
    /// Not enough free space for the test file.
    InsufficientSpace { needed: u64, available: u64 },
    /// The user cancelled the benchmark.
    Cancelled,
    /// An I/O operation failed.
    Io { context: String, source: io::Error },
}

impl Error {
    pub(crate) fn io(context: impl Into<String>, source: io::Error) -> Self {
        Error::Io {
            context: context.into(),
            source,
        }
    }

    pub(crate) fn io_at(what: &str, path: &Path, source: io::Error) -> Self {
        Error::io(format!("{what} {}", path.display()), source)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidConfig(msg) => write!(f, "invalid settings: {msg}"),
            Error::InvalidTarget(p) => write!(f, "{} is not an existing folder", p.display()),
            Error::InsufficientSpace { needed, available } => write!(
                f,
                "not enough free space: the test needs {} but only {} are free",
                format_size_binary(*needed),
                format_size_binary(*available)
            ),
            Error::Cancelled => write!(f, "cancelled"),
            Error::Io { context, source } => write!(f, "{context}: {source}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
