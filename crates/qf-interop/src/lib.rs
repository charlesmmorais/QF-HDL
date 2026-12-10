//! # qf-interop — OpenQASM interoperability
//!
//! Bridges QF-HDL and the OpenQASM ecosystem (Qiskit, Cirq, …) without
//! giving up QF-HDL's semantics:
//!
//! * **export** a QF-HDL circuit (logical, or a physical plan) to
//!   OpenQASM 3.0 with `stdgates.inc`;
//! * **import** OpenQASM 3.0 or 2.0 into a QF-HDL circuit and, when the
//!   program fits the core language, into QF-HDL source.
//!
//! Translation never fails silently. Constructs without an equivalent are
//! either reported in a [`Report`] (when meaning is preserved or the loss is
//! harmless and stated) or rejected with an [`InteropError`] that points at
//! the offending line. Gate decompositions are exact up to global phase and
//! say so.

mod angle;
mod export;
mod import;
mod lexer;
mod stdgates;
mod to_qfhdl;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use angle::format_angle;
pub use export::{ExportOptions, to_openqasm3};
pub use import::{Imported, Register, from_openqasm};
pub use to_qfhdl::to_qfhdl_source;

/// How serious a report entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Meaning preserved exactly (e.g. a decomposition up to global phase).
    Info,
    /// Something was dropped or changed; the entry says what and why.
    Loss,
}

/// One entry of a translation report.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Entry {
    pub level: Level,
    /// 1-based source line, when the entry refers to one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub message: String,
}

/// What a translation preserved and what it did not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub entries: Vec<Entry>,
}

impl Report {
    fn add(&mut self, level: Level, line: Option<u32>, message: impl Into<String>) {
        let e = Entry {
            level,
            line,
            message: message.into(),
        };
        if !self.entries.contains(&e) {
            self.entries.push(e);
        }
    }

    pub(crate) fn info(&mut self, line: Option<u32>, message: impl Into<String>) {
        self.add(Level::Info, line, message);
    }

    pub(crate) fn loss(&mut self, line: Option<u32>, message: impl Into<String>) {
        self.add(Level::Loss, line, message);
    }

    /// True when nothing was lost.
    pub fn is_lossless(&self) -> bool {
        self.entries.iter().all(|e| e.level == Level::Info)
    }
}

/// Translated text with its report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Translation {
    pub text: String,
    pub report: Report,
}

/// A translation that cannot be performed faithfully.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub struct InteropError {
    /// 1-based position in the OpenQASM source, when the error has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl fmt::Display for InteropError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let (Some(l), Some(c)) = (self.line, self.column) {
            write!(f, "{l}:{c}: ")?;
        }
        f.write_str(&self.message)?;
        if let Some(h) = &self.hint {
            write!(f, " (hint: {h})")?;
        }
        Ok(())
    }
}

impl InteropError {
    pub(crate) fn at(line: u32, column: u32, message: impl Into<String>) -> Self {
        InteropError {
            line: Some(line),
            column: Some(column),
            message: message.into(),
            hint: None,
        }
    }

    /// An error about the program as a whole (no single source position).
    pub(crate) fn general(message: impl Into<String>) -> Self {
        InteropError {
            line: None,
            column: None,
            message: message.into(),
            hint: None,
        }
    }

    pub(crate) fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}
