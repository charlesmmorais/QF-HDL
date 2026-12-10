//! # qf-api — the QF-HDL toolchain behind one versioned interface
//!
//! The CLI, the MCP server, the language server and the Studio all call this
//! crate; none of them reaches into the compiler crates directly. Results are
//! plain serializable values tagged with a versioned `schema`, so agents and
//! scripts can depend on their shape.
//!
//! The crate is portable (no I/O, no threads required): built without the
//! default `parallel` feature it compiles for `wasm32-unknown-unknown`, which
//! keeps a browser version of the Studio possible.
//!
//! ```
//! let doc = qf_api::Document::new("bell.qf", "qfhdl 0.1;
//! module Bell() -> bit[2] {
//!     qubit a, b;
//!     h a; cx a, b;
//!     let r = measure [a, b];
//!     discard a; discard b;
//!     return r;
//! }");
//! assert!(doc.check().ok);
//! let run = doc.run("Bell", &[], &Default::default()).unwrap();
//! assert_eq!(run.exact.unwrap().outcomes.len(), 2);
//! ```

mod diagnostics;
mod document;
mod editor;
mod qfc_doc;

use serde::Serialize;

pub use diagnostics::{ApiDiagnostic, ApiEdit, ApiLabel, ApiSuggestion, Range};
pub use document::{
    BuildOptions, BuildReport, CheckReport, CircuitReport, DeployInfo, Document, ExportTarget,
    FabricInfo, FabricView, ReproduceReport,
};
pub use editor::{Completion, CompletionKind, EditorAnalysis, HoverInfo, Symbol, SymbolKind};
pub use qf_compile::{Options as SynthesisOptions, Synthesis, Truth};
pub use qf_interop::{ExportOptions, InteropError, Report as InteropReport, Translation};
pub use qf_sim::{RunConfig, RunResult};
pub use qf_syntax::diag::Severity;
pub use qf_syntax::span::Position;
pub use qf_verify::{Limits as VerifyLimits, Verdict};

pub const TOOL: &str = "qf-hdl";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Schema identifiers of every result. A change to a result's shape changes
/// its identifier.
pub mod schema {
    pub const API: &str = "qf.api.v1";
    pub const CHECK: &str = "qf.check.v1";
    pub const SYNTAX: &str = "qf.syntax.v1";
    pub const CIRCUIT: &str = "qf.circuit.v1";
    pub const FABRIC: &str = "qf.fabric.v1";
    pub const BUILD: &str = "qf.build.v1";
    pub const REPRODUCE: &str = "qf.reproduce.v1";
    pub const IMPORT: &str = "qf.import.v1";
    pub const ORACLE: &str = "qf.oracle.v1";
    pub const EXPLAIN: &str = "qf.explain.v1";
    pub const ERROR: &str = "qf.error.v1";
}

/// Why a request could not be served.
#[derive(Debug, Clone, PartialEq, Serialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApiError {
    #[error("the program has {} error(s)", diagnostics.iter().filter(|d| d.is_error()).count())]
    Diagnostics { diagnostics: Vec<ApiDiagnostic> },
    #[error("{what}")]
    NotFound {
        what: String,
        candidates: Vec<String>,
    },
    #[error("{0}")]
    Interop(#[from] InteropError),
    #[error("QFC: {message}")]
    Qfc { message: String },
    #[error("simulation: {message}")]
    Simulation { message: String },
    #[error("invalid request: {message}")]
    Invalid { message: String },
    /// The independent verifier refuted the plan, so it is not exported.
    #[error("`{deploy}`: the verifier refuted the plan ({}); a refuted plan is not exported", failed.join(", "))]
    Refuted { deploy: String, failed: Vec<String> },
    /// Verification was required, and the verifier could not decide the plan.
    #[error("`{deploy}`: the verifier could not decide {}; a verified plan was required", undecided.iter().map(|u| u.check.as_str()).collect::<Vec<_>>().join(", "))]
    NotVerified {
        deploy: String,
        undecided: Vec<UndecidedCheck>,
    },
}

/// A verification check left undecided, and what would make it decidable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UndecidedCheck {
    pub check: String,
    pub detail: String,
    pub remedy: String,
}

impl ApiError {
    /// The error as a versioned JSON value.
    pub fn to_json(&self) -> serde_json::Value {
        let mut v = serde_json::to_value(self).unwrap_or_default();
        if let Some(m) = v.as_object_mut() {
            m.insert("schema".into(), schema::ERROR.into());
            m.insert("message".into(), self.to_string().into());
        }
        v
    }
}

// ── stateless tools ─────────────────────────────────────────────────────────

/// Result of a syntax-only check.
#[derive(Debug, Clone, Serialize)]
pub struct SyntaxReport {
    pub schema: &'static str,
    pub ok: bool,
    pub diagnostics: Vec<ApiDiagnostic>,
}

/// Check the surface grammar only (manuscript §11), without names, types,
/// ownership or fabrics. This is the judgment the reference recognizer of
/// Appendix C makes, and the conformance suite compares the two.
pub fn check_syntax(source: &str) -> SyntaxReport {
    let parsed = qf_syntax::parse(source);
    let index = qf_syntax::span::LineIndex::new(source);
    let diagnostics: Vec<ApiDiagnostic> = parsed
        .diagnostics
        .into_iter()
        .map(|d| ApiDiagnostic::new(d, &index))
        .collect();
    SyntaxReport {
        schema: schema::SYNTAX,
        ok: !diagnostics.iter().any(ApiDiagnostic::is_error),
        diagnostics,
    }
}

/// Documentation of a diagnostic code.
#[derive(Debug, Clone, Serialize)]
pub struct Explanation {
    pub schema: &'static str,
    pub code: &'static str,
    pub title: &'static str,
    pub origin: &'static str,
    pub explanation: &'static str,
}

/// Explain a diagnostic code (`E1005`, case-insensitive).
pub fn explain(code: &str) -> Result<Explanation, ApiError> {
    let upper = code.trim().to_ascii_uppercase();
    qf_semantics::lookup_code(&upper)
        .map(|c| Explanation {
            schema: schema::EXPLAIN,
            code: c.code,
            title: c.title,
            origin: c.origin,
            explanation: c.explanation,
        })
        .ok_or_else(|| ApiError::NotFound {
            what: format!("unknown diagnostic code `{code}`"),
            candidates: qf_semantics::CATALOG
                .iter()
                .filter(|c| c.code.starts_with(upper.get(..2).unwrap_or("")))
                .map(|c| c.code.to_owned())
                .collect(),
        })
}

/// Every diagnostic code.
pub fn catalog() -> Vec<Explanation> {
    qf_semantics::CATALOG
        .iter()
        .map(|c| Explanation {
            schema: schema::EXPLAIN,
            code: c.code,
            title: c.title,
            origin: c.origin,
            explanation: c.explanation,
        })
        .collect()
}

/// An OpenQASM program translated to QF-HDL.
#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub schema: &'static str,
    pub openqasm_version: String,
    /// QF-HDL source; it passes `check` (verified before returning).
    pub source: String,
    pub report: InteropReport,
}

/// Translate OpenQASM 3/2 into QF-HDL source, re-checked by the front end.
pub fn import_openqasm(text: &str, module: &str) -> Result<ImportReport, ApiError> {
    let imp = qf_interop::from_openqasm(text, module)?;
    let t = qf_interop::to_qfhdl_source(&imp)?;
    let doc = Document::new(format!("{module}.qf"), t.text.clone());
    if doc.has_errors() {
        // A generator bug, never the user's: report it rather than hand over broken code.
        return Err(ApiError::Invalid {
            message: format!(
                "internal: generated QF-HDL does not check: {}",
                doc.diagnostics()
                    .iter()
                    .map(|d| d.message.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        });
    }
    Ok(ImportReport {
        schema: schema::IMPORT,
        openqasm_version: imp.version,
        source: t.text,
        report: t.report,
    })
}

/// Exact minimum CX count for a long-range CX on a line (manuscript A.2).
#[derive(Debug, Clone, Serialize)]
pub struct OracleReport {
    pub schema: &'static str,
    pub qubits: usize,
    pub control: usize,
    pub target: usize,
    pub restore_layout: bool,
    pub min_cx: usize,
    pub sequence: Vec<(usize, usize)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permutation: Option<Vec<usize>>,
    pub states_explored: usize,
    pub method: &'static str,
}

pub fn oracle_line_cx(
    qubits: usize,
    control: usize,
    target: usize,
    restore_layout: bool,
) -> Result<OracleReport, ApiError> {
    if control >= qubits || target >= qubits || control == target {
        return Err(ApiError::Invalid {
            message: format!("control and target must be distinct sites below {qubits}"),
        });
    }
    let p = qf_compile::oracle::Problem::line_cx(qubits, control, target, !restore_layout);
    let s = qf_compile::oracle::min_cx(&p).map_err(|e| ApiError::Invalid {
        message: e.to_string(),
    })?;
    Ok(OracleReport {
        schema: schema::ORACLE,
        qubits,
        control,
        target,
        restore_layout,
        min_cx: s.cx_count,
        sequence: s.sequence,
        permutation: s.permutation,
        states_explored: s.states_explored,
        method: "breadth-first search over GF(2) linear reversible maps (exact)",
    })
}

/// Presentation text of a sealed QFC document (stable member order, indented).
pub fn qfc_text(qfc: &serde_json::Value) -> Result<String, ApiError> {
    qf_qfc::to_pretty(qfc).map_err(|e| ApiError::Qfc {
        message: e.to_string(),
    })
}

/// Open a QFC file and check its integrity (hash and strict JSON).
pub fn open_qfc(text: &str) -> Result<serde_json::Value, ApiError> {
    qf_qfc::open(text).map_err(|e| ApiError::Qfc {
        message: e.to_string(),
    })
}
