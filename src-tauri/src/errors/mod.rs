//! Structured error type returned to the frontend.
//!
//! The Electron build rejected brew failures with `{ success:false, output, error, code }`.
//! The renderer depends on that exact shape, so `BrewFailure` serialises to it.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{error}")]
pub struct BrewFailure {
    pub success: bool,
    pub output: String,
    pub error: String,
    pub code: i32,
}

impl BrewFailure {
    pub fn new(error: impl Into<String>) -> Self {
        Self {
            success: false,
            output: String::new(),
            error: error.into(),
            code: -1,
        }
    }

    pub fn with_output(output: impl Into<String>, error: impl Into<String>, code: i32) -> Self {
        Self {
            success: false,
            output: output.into(),
            error: error.into(),
            code,
        }
    }

    pub fn invalid(error: impl Into<String>) -> Self {
        Self::new(error)
    }
}

impl From<std::io::Error> for BrewFailure {
    fn from(e: std::io::Error) -> Self {
        Self::new(e.to_string())
    }
}
