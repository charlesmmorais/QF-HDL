//! # qf-fabric
//!
//! The target-architecture model of QF-HDL (manuscript §7.1): a graph
//! `G = (V, E)` of sites with static edges, switchable couplers with an
//! initial state, a native capability set, durations (integer picoseconds) and
//! optional per-capability error probabilities (revision-4 `error` item).
//!
//! A [`Fabric`] can only be obtained through validation ([`Fabric::from_decl`]),
//! so every value of the type satisfies its invariants.

mod layout;
mod topology;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use qf_ir::GateKind;
use qf_syntax::ast::{Decl, FabricDecl, FabricItem, File};
use qf_syntax::diag::Diagnostic;
use qf_syntax::span::Span;
use serde::{Deserialize, Serialize};

pub use layout::{Layout, LayoutKind, Point};
pub use topology::{ActiveSet, EdgeFilter, Route};

/// Schema identifier of the serialized fabric.
pub const SCHEMA: &str = "qf.fabric.v1";

/// Upper bound on sites accepted by the model (keeps distance matrices small).
pub const MAX_SITES: u32 = 4096;

/// Capability names that are not gates.
pub const MEASURE: &str = "measure";
pub const RESET: &str = "reset";
/// Duration of a coupler reconfiguration (manuscript §7.1).
pub const CONFIGURE: &str = "configure";

/// An undirected edge, stored with `a < b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Edge {
    pub a: u32,
    pub b: u32,
}

impl Edge {
    /// Normalized edge. Panics in debug builds on self-loops (validated earlier).
    pub fn new(x: u32, y: u32) -> Edge {
        debug_assert_ne!(x, y, "self-loop");
        Edge {
            a: x.min(y),
            b: x.max(y),
        }
    }

    pub fn other(self, s: u32) -> u32 {
        if s == self.a { self.b } else { self.a }
    }

    pub fn touches(self, s: u32) -> bool {
        self.a == s || self.b == s
    }
}

impl fmt::Display for Edge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}<->{}", self.a, self.b)
    }
}

/// A switchable coupler (manuscript §7.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coupler {
    pub edge: Edge,
    pub initially_on: bool,
}

/// A validated fabric.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fabric {
    pub name: String,
    pub sites: u32,
    /// Always-active edges.
    pub edges: BTreeSet<Edge>,
    pub couplers: Vec<Coupler>,
    /// Native capabilities (`h`, `cx`, `measure`, `reset`, …).
    pub native: BTreeSet<String>,
    /// Durations in picoseconds, by capability name (and `configure`).
    pub durations: BTreeMap<String, u64>,
    /// Error probability per capability, in `[0, 1)`.
    pub errors: BTreeMap<String, f64>,
    /// Source span of the declaration (not serialized).
    #[serde(skip)]
    pub span: Span,
}

/// Every name accepted in `native { … }`.
pub fn known_capabilities() -> impl Iterator<Item = &'static str> {
    GateKind::ALL
        .iter()
        .filter(|g| !matches!(g, GateKind::Sdg | GateKind::Tdg))
        .map(|g| g.name())
        .chain([MEASURE, RESET])
}

fn is_known_capability(name: &str) -> bool {
    known_capabilities().any(|c| c == name)
}

impl Fabric {
    /// Validate a declaration. Returns the fabric unless an error (E2003) was
    /// found; warnings are returned in both cases.
    pub fn from_decl(decl: &FabricDecl) -> (Option<Fabric>, Vec<Diagnostic>) {
        Builder::new(decl).build()
    }

    /// Validate every fabric of a parsed file.
    pub fn all_from_file(file: &File) -> (Vec<Fabric>, Vec<Diagnostic>) {
        let mut out = Vec::new();
        let mut diags = Vec::new();
        for d in &file.decls {
            if let Decl::Fabric(f) = d {
                let (fabric, ds) = Fabric::from_decl(f);
                out.extend(fabric);
                diags.extend(ds);
            }
        }
        (out, diags)
    }

    pub fn supports(&self, capability: &str) -> bool {
        self.native.contains(capability)
    }

    pub fn supports_gate(&self, g: GateKind) -> bool {
        self.supports(g.capability())
    }

    pub fn duration(&self, capability: &str) -> Option<u64> {
        self.durations.get(capability).copied()
    }

    pub fn error(&self, capability: &str) -> Option<f64> {
        self.errors.get(capability).copied()
    }

    pub fn coupler(&self, e: Edge) -> Option<&Coupler> {
        self.couplers.iter().find(|c| c.edge == e)
    }

    /// Couplers that are on before any reconfiguration.
    pub fn initial_active(&self) -> ActiveSet {
        ActiveSet::from_iter(
            self.couplers
                .iter()
                .filter(|c| c.initially_on)
                .map(|c| c.edge),
        )
    }

    /// Whether `a`–`b` can interact given the active couplers.
    pub fn adjacent(&self, a: u32, b: u32, active: &ActiveSet) -> bool {
        if a == b || a >= self.sites || b >= self.sites {
            return false;
        }
        let e = Edge::new(a, b);
        self.edges.contains(&e) || active.contains(e)
    }

    /// Whether the fabric defines every duration needed to time `capabilities`.
    pub fn missing_durations<'a>(
        &self,
        capabilities: impl IntoIterator<Item = &'a str>,
    ) -> Vec<&'a str> {
        capabilities
            .into_iter()
            .filter(|c| !self.durations.contains_key(*c))
            .collect()
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Validation
// ─────────────────────────────────────────────────────────────────────────────

struct Builder<'d> {
    decl: &'d FabricDecl,
    diags: Vec<Diagnostic>,
}

impl<'d> Builder<'d> {
    fn new(decl: &'d FabricDecl) -> Self {
        Builder {
            decl,
            diags: Vec::new(),
        }
    }

    fn err(&mut self, span: Span, message: impl Into<String>, label: impl Into<String>) {
        self.diags.push(
            Diagnostic::error("E2003", message)
                .with_primary(span, label)
                .with_rule("§7.1 fabric declaration"),
        );
    }

    fn build(mut self) -> (Option<Fabric>, Vec<Diagnostic>) {
        let decl = self.decl;
        let mut sites: Option<(u32, Span)> = None;
        for item in &decl.items {
            if let FabricItem::Sites { count, span } = item {
                if let Some((_, first)) = sites {
                    self.diags.push(
                        Diagnostic::error("E2003", "`sites` is declared more than once")
                            .with_primary(*span, "second declaration")
                            .with_secondary(first, "first declaration"),
                    );
                } else if count.value == 0 || count.value > u64::from(MAX_SITES) {
                    self.err(
                        count.span,
                        format!("site count must be in 1..={MAX_SITES}"),
                        "invalid count",
                    );
                    sites = Some((0, *span));
                } else {
                    sites = Some((count.value as u32, *span));
                }
            }
        }
        let Some((n, _)) = sites else {
            self.diags.push(
                Diagnostic::error(
                    "E2003",
                    format!("fabric `{}` does not declare `sites`", decl.name.name),
                )
                .with_primary(decl.name.span, "missing `sites N;`")
                .with_rule("§7.1 fabric declaration"),
            );
            return (None, self.diags);
        };

        let mut edges = BTreeSet::new();
        let mut edge_spans: BTreeMap<Edge, Span> = BTreeMap::new();
        let mut couplers = Vec::new();
        let mut native = BTreeSet::new();
        let mut durations = BTreeMap::new();
        let mut errors = BTreeMap::new();
        let mut seen_names: BTreeMap<(&'static str, String), Span> = BTreeMap::new();

        for item in &decl.items {
            match item {
                FabricItem::Sites { .. } => {}
                FabricItem::Connect { a, b, span } | FabricItem::Switchable { a, b, span, .. } => {
                    let mut ok = true;
                    for s in [a, b] {
                        if s.value >= u64::from(n) {
                            self.err(
                                s.span,
                                format!("site {} does not exist (fabric has {n} sites)", s.value),
                                qf_syntax::diag::valid_range("site", "sites", u64::from(n)),
                            );
                            ok = false;
                        }
                    }
                    if a.value == b.value {
                        self.err(
                            *span,
                            "an edge cannot connect a site to itself",
                            "self-loop",
                        );
                        ok = false;
                    }
                    if !ok {
                        continue;
                    }
                    let e = Edge::new(a.value as u32, b.value as u32);
                    if let Some(prev) = edge_spans.insert(e, *span) {
                        self.diags.push(
                            Diagnostic::error(
                                "E2003",
                                format!("edge {e} is declared more than once"),
                            )
                            .with_primary(*span, "duplicate edge")
                            .with_secondary(prev, "first declared here")
                            .with_note(
                                "an edge is either static (`connect`) or `switchable`, once",
                            ),
                        );
                        continue;
                    }
                    match item {
                        FabricItem::Switchable { initially_on, .. } => couplers.push(Coupler {
                            edge: e,
                            initially_on: *initially_on,
                        }),
                        _ => {
                            edges.insert(e);
                        }
                    }
                }
                FabricItem::Native { names, .. } => {
                    for id in names {
                        if !is_known_capability(&id.name) {
                            let known: Vec<&str> = known_capabilities().collect();
                            self.diags.push(
                                Diagnostic::error(
                                    "E2003",
                                    format!("unknown capability `{}`", id.name),
                                )
                                .with_primary(id.span, "not a core gate, `measure` or `reset`")
                                .with_note(format!("known capabilities: {}", known.join(", "))),
                            );
                        } else if !native.insert(id.name.clone()) {
                            self.diags.push(
                                Diagnostic::warning(
                                    "W2004",
                                    format!("capability `{}` is listed twice", id.name),
                                )
                                .with_primary(id.span, "duplicate"),
                            );
                        }
                    }
                }
                FabricItem::Duration {
                    name,
                    value,
                    value_span,
                    span,
                } => {
                    if !self.check_name(
                        "duration",
                        &name.name,
                        name.span,
                        *span,
                        &mut seen_names,
                        true,
                    ) {
                        continue;
                    }
                    match value.picoseconds() {
                        Some(ps) => {
                            durations.insert(name.name.clone(), ps);
                        }
                        None => self.err(
                            *value_span,
                            "duration is not an integer number of picoseconds",
                            "too fine or too large",
                        ),
                    }
                }
                FabricItem::Error {
                    name,
                    value,
                    value_span,
                    span,
                } => {
                    if !self.check_name(
                        "error",
                        &name.name,
                        name.span,
                        *span,
                        &mut seen_names,
                        false,
                    ) {
                        continue;
                    }
                    match value.parse::<f64>() {
                        Ok(p) if (0.0..1.0).contains(&p) => {
                            errors.insert(name.name.clone(), p);
                        }
                        _ => self.err(
                            *value_span,
                            format!("error probability must be in [0, 1), found `{value}`"),
                            "out of range",
                        ),
                    }
                }
            }
        }

        // Durations and errors are meaningful only for available capabilities.
        for (name, span) in seen_names.iter().map(|((_, n), s)| (n, *s)) {
            if name != CONFIGURE && !native.contains(name) {
                self.diags.push(
                    Diagnostic::warning("W2005", format!("`{name}` is not native to this fabric"))
                        .with_primary(span, "the value is never used")
                        .with_note("add it to `native { … }` or remove this line"),
                );
            }
        }
        if !couplers.is_empty() && !durations.is_empty() && !durations.contains_key(CONFIGURE) {
            self.diags.push(
                Diagnostic::warning("W2006", "switchable couplers without `duration configure`")
                    .with_primary(decl.name.span, "reconfiguration cannot be timed")
                    .with_note("latency contracts that use couplers will be inconclusive (W4002)"),
            );
        }

        if self.diags.iter().any(Diagnostic::is_error) {
            return (None, self.diags);
        }
        let fabric = Fabric {
            name: decl.name.name.clone(),
            sites: n,
            edges,
            couplers,
            native,
            durations,
            errors,
            span: decl.span,
        };
        (Some(fabric), self.diags)
    }

    fn check_name(
        &mut self,
        kind: &'static str,
        name: &str,
        name_span: Span,
        item_span: Span,
        seen: &mut BTreeMap<(&'static str, String), Span>,
        allow_configure: bool,
    ) -> bool {
        let valid = is_known_capability(name) || (allow_configure && name == CONFIGURE);
        if !valid {
            let extra = if allow_configure {
                ", `measure`, `reset` or `configure`"
            } else {
                ", `measure` or `reset`"
            };
            self.diags.push(
                Diagnostic::error(
                    "E2003",
                    format!("`{kind} {name}` refers to an unknown capability"),
                )
                .with_primary(name_span, format!("expected a core gate{extra}")),
            );
            return false;
        }
        if let Some(prev) = seen.insert((kind, name.to_owned()), item_span) {
            self.diags.push(
                Diagnostic::error(
                    "E2003",
                    format!("`{kind} {name}` is declared more than once"),
                )
                .with_primary(item_span, "duplicate")
                .with_secondary(prev, "first declared here"),
            );
            return false;
        }
        true
    }
}
