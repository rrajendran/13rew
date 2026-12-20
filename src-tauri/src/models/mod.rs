//! Strongly typed request/response models shared by commands and services.

use serde::{Deserialize, Serialize};

/// Successful result of a brew invocation (`{ success:true, output, error }`).
#[derive(Debug, Clone, Serialize)]
pub struct BrewOutput {
    pub success: bool,
    pub output: String,
    pub error: String,
}

impl BrewOutput {
    pub fn ok(output: String, error: String) -> Self {
        Self {
            success: true,
            output,
            error,
        }
    }
}

/// One entry of the persisted action log (capped at 100 entries, newest first).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub action: String,
    pub target: String,
    pub success: bool,
    pub error: Option<String>,
}

/// An entry parsed from a Brewfile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BrewfileEntry {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
}

/// Options for `brewfile_import`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ImportOptions {
    #[serde(rename = "dryRun")]
    pub dry_run: Option<bool>,
}
