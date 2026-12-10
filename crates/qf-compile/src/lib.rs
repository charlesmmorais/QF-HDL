//! # qf-compile — Adaptive Synthesis Engine
//!
//! Turns an elaborated module and a Synthesis Contract into a physical plan
//! on a fabric (manuscript §7):
//!
//! 1. simplify the logical circuit;
//! 2. prove what can be proven up front (site count, contract lower bounds);
//! 3. enumerate placements × routing policies — direct, switchable coupler,
//!    SWAP chains (free / restored), CX bridge, state-aware clean transfer;
//! 4. realize gates natively, simplify, schedule (ASAP) and measure;
//! 5. filter hard constraints in three-valued logic;
//! 6. order lexicographically by `prefer`, report the Pareto set;
//! 7. label the result honestly: `optimal` only against a proven bound.
//!
//! Plans produced here are *candidates*: `qf-verify` checks them
//! independently before anything is called a verified plan.

pub mod contract;
pub mod native;
pub mod oracle;
pub mod peephole;
pub mod route;
pub mod schedule;
pub mod search;

use qf_fabric::Fabric;
use qf_syntax::ast::{Decl, DeployDecl, File, GenericArg};
use qf_syntax::diag::Diagnostic;

pub use contract::{Contract, Metric, Metrics, RequirementResult, Truth};
pub use route::{Policy, Routing, Strategy, StrategyUse};
pub use schedule::{Schedule, Slot};
pub use search::{
    Candidate, Exploration, LowerBounds, Options, Plan, Quality, Status, Synthesis, synthesize,
};

/// Compile one `deploy` declaration of `file` (source text `src`) against the
/// given fabrics (declared in the file or loaded from profiles).
pub fn compile_deploy(
    file: &File,
    src: &str,
    deploy: &DeployDecl,
    fabrics: &[Fabric],
    opts: &Options,
) -> Result<Synthesis, Vec<Diagnostic>> {
    let mut diags = Vec::new();
    let mut args = Vec::new();
    for a in &deploy.generic_args {
        match a {
            GenericArg::Int(i) => args.push(i.value),
            GenericArg::Name(n) => diags.push(
                Diagnostic::error(
                    "E1010",
                    format!("generic argument `{}` must be an integer constant", n.name),
                )
                .with_primary(n.span, "not a constant"),
            ),
        }
    }
    let module_exists = file
        .decls
        .iter()
        .any(|d| matches!(d, Decl::Module(m) if m.name.name == deploy.module.name));
    if !module_exists {
        diags.push(
            Diagnostic::error(
                "E4005",
                format!("module `{}` is not declared", deploy.module.name),
            )
            .with_primary(deploy.module.span, "unknown module"),
        );
    }
    let fabric = fabrics.iter().find(|f| f.name == deploy.fabric.name);
    if fabric.is_none() {
        let known: Vec<&str> = fabrics.iter().map(|f| f.name.as_str()).collect();
        let mut d = Diagnostic::error(
            "E4005",
            format!("fabric `{}` is not declared", deploy.fabric.name),
        )
        .with_primary(deploy.fabric.span, "unknown fabric");
        if !known.is_empty() {
            d = d.with_note(format!("available fabrics: {}", known.join(", ")));
        }
        diags.push(d);
    }
    if !diags.is_empty() {
        return Err(diags);
    }
    let fabric = fabric.expect("checked above");
    let el = qf_semantics::elaborate(file, &deploy.module.name, &args).map_err(|mut ds| {
        for d in &mut ds {
            if d.code == "E4005" {
                d.labels.clear();
                *d = d
                    .clone()
                    .with_primary(deploy.module.span, "instantiated here");
            }
        }
        ds
    })?;
    let (contract, cdiags) = Contract::from_deploy(deploy, src, &el, fabric);
    if cdiags.iter().any(Diagnostic::is_error) {
        return Err(cdiags);
    }
    let mut syn = synthesize(&el, fabric, &contract, opts);
    let mut all = cdiags;
    all.append(&mut syn.diagnostics);
    syn.diagnostics = all;
    Ok(syn)
}
