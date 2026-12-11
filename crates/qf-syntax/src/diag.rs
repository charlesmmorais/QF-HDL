//! Structured diagnostics (manuscript §6.2: "errors carry position, excerpt,
//! rule and suggestions; suggestions must declare whether they were verified").
//!
//! Diagnostics are plain data (serializable for the API, MCP and LSP) with a
//! terminal renderer in the style of `rustc`.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::span::{LineIndex, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

/// A secondary or primary annotated span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub span: Span,
    pub message: String,
    pub primary: bool,
}

/// A replacement of `span` by `text`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEdit {
    pub span: Span,
    pub text: String,
}

/// A proposed fix. `verified` is true only if the toolchain re-checked the
/// program with the fix applied and the diagnostic disappeared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub message: String,
    pub edits: Vec<TextEdit>,
    pub verified: bool,
}

/// One diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable code: `E0xxx` syntax, `E1xxx` linearity/types, `E2xxx` fabric,
    /// `E3xxx` backend, `E4xxx`/`W4xxx` synthesis contract (manuscript §6.2).
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub labels: Vec<Label>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<Suggestion>,
    /// Manuscript rule reference, e.g. `"§6.2 linear ownership"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
}

impl Diagnostic {
    pub fn new(code: &str, severity: Severity, message: impl Into<String>) -> Self {
        Diagnostic {
            code: code.to_owned(),
            severity,
            message: message.into(),
            labels: vec![],
            notes: vec![],
            suggestions: vec![],
            rule: None,
        }
    }

    pub fn error(code: &str, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Error, message)
    }

    pub fn warning(code: &str, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Warning, message)
    }

    pub fn with_primary(mut self, span: Span, message: impl Into<String>) -> Self {
        self.labels.push(Label {
            span,
            message: message.into(),
            primary: true,
        });
        self
    }

    pub fn with_secondary(mut self, span: Span, message: impl Into<String>) -> Self {
        self.labels.push(Label {
            span,
            message: message.into(),
            primary: false,
        });
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn with_rule(mut self, rule: impl Into<String>) -> Self {
        self.rule = Some(rule.into());
        self
    }

    pub fn with_suggestion(mut self, s: Suggestion) -> Self {
        self.suggestions.push(s);
        self
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// Primary span, if any.
    pub fn primary_span(&self) -> Option<Span> {
        self.labels
            .iter()
            .find(|l| l.primary)
            .or_else(|| self.labels.first())
            .map(|l| l.span)
    }

    /// Render for a terminal. `color` enables ANSI escapes.
    pub fn render(&self, file: &str, source: &str, color: bool) -> String {
        let idx = LineIndex::new(source);
        let paint = |code: &str, s: &str| {
            if color {
                format!("\x1b[{code}m{s}\x1b[0m")
            } else {
                s.to_owned()
            }
        };
        let (sev, sev_color) = match self.severity {
            Severity::Error => ("error", "1;31"),
            Severity::Warning => ("warning", "1;33"),
            Severity::Info => ("info", "1;36"),
            Severity::Hint => ("hint", "1;32"),
        };
        let mut out = String::new();
        let _ = writeln!(
            out,
            "{}{} {}",
            paint(sev_color, &format!("{sev}[{}]", self.code)),
            paint("1", ":"),
            paint("1", &self.message)
        );
        let mut labels = self.labels.clone();
        labels.sort_by_key(|l| (l.span.start, !l.primary));
        let width = labels
            .iter()
            .map(|l| idx.line_of(l.span.start as usize) + 1)
            .max()
            .unwrap_or(1)
            .to_string()
            .len();
        let gutter = " ".repeat(width);
        if let Some(p) = self.primary_span() {
            let (l, c) = idx.human(p.start as usize);
            let _ = writeln!(out, "{gutter}{} {file}:{l}:{c}", paint("1;34", "-->"));
        }
        if !labels.is_empty() {
            let _ = writeln!(out, "{gutter} {}", paint("1;34", "|"));
        }
        for label in &labels {
            let line = idx.line_of(label.span.start as usize);
            let range = idx.line_range(line);
            let text = &source[range.clone()];
            let start_col = source[range.start..(label.span.start as usize).max(range.start)]
                .chars()
                .count();
            let end = (label.span.end as usize).clamp(label.span.start as usize, range.end);
            let len = source[label.span.start as usize..end]
                .chars()
                .count()
                .max(1);
            let num = format!("{:>width$}", line + 1);
            let _ = writeln!(out, "{} {} {text}", paint("1;34", &num), paint("1;34", "|"));
            let (mark, mcolor) = if label.primary {
                ("^", sev_color)
            } else {
                ("-", "1;34")
            };
            let _ = writeln!(
                out,
                "{gutter} {} {}{} {}",
                paint("1;34", "|"),
                " ".repeat(start_col),
                paint(mcolor, &mark.repeat(len)),
                paint(mcolor, &label.message)
            );
        }
        for note in &self.notes {
            let _ = writeln!(out, "{gutter} {} note: {note}", paint("1;34", "="));
        }
        if let Some(rule) = &self.rule {
            let _ = writeln!(out, "{gutter} {} rule: {rule}", paint("1;34", "="));
        }
        for s in &self.suggestions {
            let tag = if s.verified {
                "verified"
            } else {
                "not verified"
            };
            let _ = writeln!(
                out,
                "{gutter} {} help ({tag}): {}",
                paint("1;34", "="),
                s.message
            );
        }
        out
    }
}

/// Label for an out-of-range index into `len` slots (sites, array elements):
/// the valid range in words, inclusive at both ends. Messages are read by
/// students, so it avoids Rust's half-open `0..len`, where `0..3` reads as if
/// 3 were valid.
/// `one` and `many` are the singular and plural nouns (`"site"`, `"sites"`).
pub fn valid_range(one: &str, many: &str, len: u64) -> String {
    match len {
        0 => format!("there are no valid {many}"),
        1 => format!("the only valid {one} is 0"),
        n => format!("valid {many} are 0 to {}", n - 1),
    }
}

/// Sort diagnostics by position, then severity.
pub fn sort(diags: &mut [Diagnostic]) {
    diags.sort_by_key(|d| (d.primary_span().map_or(0, |s| s.start), d.severity));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_range_is_inclusive_and_in_words() {
        assert_eq!(valid_range("site", "sites", 3), "valid sites are 0 to 2");
        assert_eq!(
            valid_range("index", "indices", 1),
            "the only valid index is 0"
        );
        assert_eq!(valid_range("site", "sites", 0), "there are no valid sites");
    }

    #[test]
    fn renders_rustc_style() {
        let src = "qfhdl 0.1;\nmodule M() { h q }\n";
        let d = Diagnostic::error("E0001", "expected `;`")
            .with_primary(Span::new(27, 28), "expected `;` here")
            .with_rule("§11 grammar");
        let r = d.render("m.qfhdl", src, false);
        assert!(r.contains("error[E0001]: expected `;`"), "{r}");
        assert!(r.contains("--> m.qfhdl:2:17"), "{r}");
        assert!(r.contains("^ expected `;` here"), "{r}");
    }
}
