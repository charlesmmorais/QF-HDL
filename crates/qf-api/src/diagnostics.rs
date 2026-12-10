//! Diagnostics with editor positions (LSP UTF-16 columns and byte offsets).

use qf_semantics::lookup_code;
use qf_syntax::diag::{Diagnostic, Severity};
use qf_syntax::span::{LineIndex, Position, Span};
use serde::Serialize;

/// A source range, in both coordinate systems editors use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Range {
    pub start: Position,
    pub end: Position,
    pub start_byte: u32,
    pub end_byte: u32,
}

impl Range {
    pub(crate) fn of(span: Span, idx: &LineIndex) -> Range {
        Range {
            start: idx.position(span.start as usize),
            end: idx.position(span.end as usize),
            start_byte: span.start,
            end_byte: span.end,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiLabel {
    pub range: Range,
    pub message: String,
    pub primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiEdit {
    pub range: Range,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiSuggestion {
    pub message: String,
    pub edits: Vec<ApiEdit>,
    /// True only if the toolchain re-checked the program with the fix applied.
    pub verified: bool,
}

/// A diagnostic ready for an editor, a terminal or an agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiDiagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    /// Catalog title of the code (`qf explain <code>` gives the full text).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    pub labels: Vec<ApiLabel>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<ApiSuggestion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// The original diagnostic, for terminal rendering.
    #[serde(skip)]
    pub(crate) raw: Diagnostic,
}

impl ApiDiagnostic {
    pub(crate) fn new(d: Diagnostic, idx: &LineIndex) -> Self {
        ApiDiagnostic {
            code: d.code.clone(),
            severity: d.severity,
            message: d.message.clone(),
            title: lookup_code(&d.code).map(|c| c.title),
            range: d.primary_span().map(|s| Range::of(s, idx)),
            labels: d
                .labels
                .iter()
                .map(|l| ApiLabel {
                    range: Range::of(l.span, idx),
                    message: l.message.clone(),
                    primary: l.primary,
                })
                .collect(),
            notes: d.notes.clone(),
            suggestions: d
                .suggestions
                .iter()
                .map(|s| ApiSuggestion {
                    message: s.message.clone(),
                    edits: s
                        .edits
                        .iter()
                        .map(|e| ApiEdit {
                            range: Range::of(e.span, idx),
                            text: e.text.clone(),
                        })
                        .collect(),
                    verified: s.verified,
                })
                .collect(),
            rule: d.rule.clone(),
            raw: d,
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// Terminal rendering with source excerpt; `color` enables ANSI escapes.
    pub fn render(&self, file: &str, source: &str, color: bool) -> String {
        self.raw.render(file, source, color)
    }
}
