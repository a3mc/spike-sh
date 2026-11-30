//! Subset of cargo's `--message-format=json` compiler messages used by the lint gate.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Diagnostic {
    pub reason: Option<String>,
    pub message: Option<DiagnosticMessage>,
}

#[derive(Debug, Deserialize)]
pub struct DiagnosticMessage {
    pub code: Option<DiagnosticCode>,
    pub message: Option<String>,
    pub rendered: Option<String>,
    pub spans: Vec<DiagnosticSpan>,
    pub level: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DiagnosticCode {
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct DiagnosticSpan {
    pub file_name: String,
    pub line_start: usize,
}
