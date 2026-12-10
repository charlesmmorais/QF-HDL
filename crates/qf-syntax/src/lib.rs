//! # qf-syntax
//!
//! Front end of the QF-HDL language (manuscript §11): a hand-written lexer and
//! recursive-descent parser producing a span-annotated AST, with error recovery
//! so that one pass reports every syntax error (needed by the editor and LSP).
//!
//! The accepted language is the core EBNF of manuscript §11 plus the revision-4
//! extensions documented in the manuscript (`error <name> = <p>;` in fabrics).

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod span;

pub use diag::{Diagnostic, Severity};
pub use parser::{ParseOutput, parse};
pub use span::{LineIndex, Span};
