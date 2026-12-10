//! # qf-semantics
//!
//! Static semantics of QF-HDL (manuscript §6): elaboration, classical types,
//! effects and linear ownership of qubits. The output of elaboration is a
//! [`qf_ir::Circuit`] ready for synthesis and simulation.

mod codes;
mod elab;
mod value;

use std::collections::BTreeMap;

use qf_ir::EffectSet;
use qf_syntax::ast::{Decl, File, GenericArg};
use qf_syntax::diag::Diagnostic;
use qf_syntax::span::Span;
use serde::Serialize;

pub use codes::{CATALOG, CodeInfo, lookup as lookup_code};
pub use elab::{Elaborated, Facts};
pub use value::{ConstError, Value, binary as const_binary};

/// Language version accepted by this implementation.
pub const LANGUAGE_VERSION: &str = "0.1";

/// Generic arguments used to check a generic module that no `deploy` instantiates.
pub const DEFAULT_GENERIC_ARG: u64 = 2;

/// Summary of one callable for tooling.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CallableSummary {
    pub name: String,
    pub kind: &'static str,
    #[serde(skip)]
    pub span: Span,
    pub generics: Vec<String>,
    /// Generic arguments of each checked instance.
    pub instances: Vec<Vec<u64>>,
    /// Effects of the checked instances (union).
    pub effects: EffectSet,
    /// Exported port labels.
    pub ports: Vec<String>,
}

/// Result of checking a whole file.
#[derive(Debug, Clone, Default)]
pub struct Analysis {
    pub diagnostics: Vec<Diagnostic>,
    pub facts: Facts,
    pub callables: Vec<CallableSummary>,
}

impl Analysis {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Generic instantiations requested by `deploy` declarations, per module.
fn deploy_instances(file: &File, diags: &mut Vec<Diagnostic>) -> BTreeMap<String, Vec<Vec<u64>>> {
    let mut out: BTreeMap<String, Vec<Vec<u64>>> = BTreeMap::new();
    for d in &file.decls {
        let Decl::Deploy(dep) = d else { continue };
        let mut args = Vec::new();
        let mut ok = true;
        for a in &dep.generic_args {
            match a {
                GenericArg::Int(i) => args.push(i.value),
                GenericArg::Name(n) => {
                    diags.push(
                        Diagnostic::error(
                            "E1010",
                            format!("generic argument `{}` must be an integer constant", n.name),
                        )
                        .with_primary(n.span, "no constant named here at file scope")
                        .with_rule(
                            "§11 deployment arguments resolve to non-negative integer constants",
                        ),
                    );
                    ok = false;
                }
            }
        }
        if ok {
            let v = out.entry(dep.module.name.clone()).or_default();
            if !v.contains(&args) {
                v.push(args);
            }
        }
    }
    out
}

/// Check every module and unitary of a parsed file.
pub fn check(file: &File) -> Analysis {
    let mut diags = Vec::new();
    if let Some(v) = &file.version {
        if v.text != LANGUAGE_VERSION {
            diags.push(
                Diagnostic::error(
                    "E1016",
                    format!("unsupported language version `{}`", v.text),
                )
                .with_primary(
                    v.span,
                    format!("this implementation accepts `qfhdl {LANGUAGE_VERSION};`"),
                )
                .with_rule("§11 the core version is 0.1"),
            );
        }
    }
    // Duplicate callable names share one namespace; fabrics have their own.
    let mut seen_callable: BTreeMap<&str, Span> = BTreeMap::new();
    let mut seen_fabric: BTreeMap<&str, Span> = BTreeMap::new();
    for d in &file.decls {
        let (map, name) = match d {
            Decl::Module(m) => (&mut seen_callable, &m.name),
            Decl::Unitary(u) => (&mut seen_callable, &u.name),
            Decl::Fabric(f) => (&mut seen_fabric, &f.name),
            Decl::Deploy(_) => continue,
        };
        if let Some(prev) = map.insert(name.name.as_str(), name.span) {
            diags.push(
                Diagnostic::error(
                    "E1013",
                    format!("`{}` is declared more than once", name.name),
                )
                .with_primary(name.span, "redeclared here")
                .with_secondary(prev, "first declared here"),
            );
        }
    }

    let instances = deploy_instances(file, &mut diags);
    let index = elab::Index::new(file);
    let mut facts = Facts::default();
    let mut callables = Vec::new();
    for d in &file.decls {
        match d {
            Decl::Module(m) => {
                let mut insts = instances.get(&m.name.name).cloned().unwrap_or_default();
                insts.retain(|a| a.len() == m.generics.len());
                if insts.is_empty() {
                    insts.push(vec![DEFAULT_GENERIC_ARG; m.generics.len()]);
                }
                let mut effects = EffectSet::EMPTY;
                let mut ports = Vec::new();
                for args in &insts {
                    let (el, ds, fs) = elab::module(&index, m, args);
                    diags.extend(ds);
                    elab::merge_facts(&mut facts, fs);
                    if let Some(el) = el {
                        effects = effects.union(el.effects);
                        for p in el.ports.keys() {
                            if !ports.contains(p) {
                                ports.push(p.clone());
                            }
                        }
                    }
                }
                callables.push(CallableSummary {
                    name: m.name.name.clone(),
                    kind: "module",
                    span: m.span,
                    generics: m.generics.iter().map(|g| g.name.clone()).collect(),
                    instances: insts,
                    effects,
                    ports,
                });
            }
            Decl::Unitary(u) => {
                let (ds, fs) = elab::unitary(&index, u);
                diags.extend(ds);
                elab::merge_facts(&mut facts, fs);
                callables.push(CallableSummary {
                    name: u.name.name.clone(),
                    kind: "unitary",
                    span: u.span,
                    generics: vec![],
                    instances: vec![vec![]],
                    effects: EffectSet::single(qf_ir::Effect::Unitary),
                    ports: vec![],
                });
            }
            _ => {}
        }
    }
    dedup(&mut diags);
    qf_syntax::diag::sort(&mut diags);
    Analysis {
        diagnostics: diags,
        facts,
        callables,
    }
}

/// Elaborate one module instance.
pub fn elaborate(file: &File, module: &str, args: &[u64]) -> Result<Elaborated, Vec<Diagnostic>> {
    let index = elab::Index::new(file);
    let Some(m) = file.decls.iter().find_map(|d| match d {
        Decl::Module(m) if m.name.name == module => Some(m),
        _ => None,
    }) else {
        return Err(vec![Diagnostic::error(
            "E4005",
            format!("module `{module}` is not declared"),
        )]);
    };
    let (el, mut diags, _) = elab::module(&index, m, args);
    dedup(&mut diags);
    match el {
        Some(e) => Ok(e),
        None => Err(diags),
    }
}

fn dedup(diags: &mut Vec<Diagnostic>) {
    let mut seen = std::collections::HashSet::new();
    diags.retain(|d| seen.insert((d.code.clone(), d.primary_span(), d.message.clone())));
}
