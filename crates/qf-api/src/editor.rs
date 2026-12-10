//! Editor support shared by the language server and the Studio: document
//! outline and completion vocabulary.

use qf_compile::Metric;
use qf_ir::GateKind;
use qf_syntax::ast::Decl;
use qf_syntax::lexer::Kw;
use serde::Serialize;

use crate::Document;
use crate::diagnostics::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Module,
    Unitary,
    Fabric,
    Deploy,
}

/// A top-level declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Symbol {
    pub kind: SymbolKind,
    pub name: String,
    /// The whole declaration.
    pub range: Range,
    /// The name only.
    pub selection_range: Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionKind {
    Keyword,
    Gate,
    Capability,
    Metric,
    Callable,
    Fabric,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Completion {
    pub label: String,
    pub kind: CompletionKind,
    pub detail: String,
}

fn gate_detail(g: GateKind) -> String {
    let params = if g.num_params() > 0 { "(θ) " } else { "" };
    let operands = if g.arity() == 2 { "a, b" } else { "q" };
    format!("{}{params}{operands} — {}-qubit gate", g.name(), g.arity())
}

/// Everything an editor needs after a change, in one response.
#[derive(Debug, Clone, Serialize)]
pub struct EditorAnalysis {
    pub check: crate::CheckReport,
    pub outline: Vec<Symbol>,
    pub completions: Vec<Completion>,
}

/// Hover text and the range it applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HoverInfo {
    pub range: Range,
    pub text: String,
}

impl Document {
    /// Diagnostics, outline and completion vocabulary.
    pub fn analysis(&self) -> EditorAnalysis {
        EditorAnalysis {
            check: self.check(),
            outline: self.outline(),
            completions: self.completions(),
        }
    }

    /// Hover at a byte offset, as a serializable value.
    pub fn hover_info(&self, offset: usize) -> Option<HoverInfo> {
        self.hover(offset)
            .map(|(range, text)| HoverInfo { range, text })
    }

    /// Top-level declarations in source order.
    pub fn outline(&self) -> Vec<Symbol> {
        self.file()
            .decls
            .iter()
            .map(|d| {
                let (kind, name, name_span, span) = match d {
                    Decl::Module(m) => {
                        (SymbolKind::Module, m.name.name.clone(), m.name.span, m.span)
                    }
                    Decl::Unitary(u) => (
                        SymbolKind::Unitary,
                        u.name.name.clone(),
                        u.name.span,
                        u.span,
                    ),
                    Decl::Fabric(f) => {
                        (SymbolKind::Fabric, f.name.name.clone(), f.name.span, f.span)
                    }
                    Decl::Deploy(dep) => (
                        SymbolKind::Deploy,
                        format!("{}@{}", dep.module.name, dep.fabric.name),
                        dep.module.span,
                        dep.span,
                    ),
                };
                Symbol {
                    kind,
                    name,
                    range: self.range(span),
                    selection_range: self.range(name_span),
                }
            })
            .collect()
    }

    /// Everything that can be typed in this file: reserved words, gates,
    /// fabric capabilities, contract metrics and the file's own names.
    /// Clients filter by prefix.
    pub fn completions(&self) -> Vec<Completion> {
        let mut out: Vec<Completion> = Vec::new();
        for kw in Kw::ALL.iter().filter(|k| !k.is_gate()) {
            out.push(Completion {
                label: kw.as_str().into(),
                kind: CompletionKind::Keyword,
                detail: "keyword".into(),
            });
        }
        for g in GateKind::ALL
            .iter()
            .filter(|g| !matches!(g, GateKind::Sdg | GateKind::Tdg))
        {
            out.push(Completion {
                label: g.name().into(),
                kind: CompletionKind::Gate,
                detail: gate_detail(*g),
            });
        }
        out.push(Completion {
            label: "reset".into(),
            kind: CompletionKind::Gate,
            detail: "reset q — return a qubit to |0⟩".into(),
        });
        for c in ["measure", "configure"] {
            out.push(Completion {
                label: c.into(),
                kind: CompletionKind::Capability,
                detail: "fabric capability".into(),
            });
        }
        for m in Metric::ALL {
            out.push(Completion {
                label: m.name().into(),
                kind: CompletionKind::Metric,
                detail: m.description().into(),
            });
        }
        for s in self.outline() {
            let kind = match s.kind {
                SymbolKind::Module | SymbolKind::Unitary => CompletionKind::Callable,
                SymbolKind::Fabric => CompletionKind::Fabric,
                SymbolKind::Deploy => continue,
            };
            out.push(Completion {
                label: s.name,
                kind,
                detail: format!("{:?} declared in this file", s.kind).to_lowercase(),
            });
        }
        out
    }
}
