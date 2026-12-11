//! Synthesis Contracts (manuscript §7.2): placement directives, hard
//! constraints (`require`) evaluated in three-valued logic, and lexicographic
//! objectives (`prefer minimize`).

use std::collections::BTreeMap;
use std::fmt;

use qf_fabric::Fabric;
use qf_semantics::{ConstError, Elaborated, Value, const_binary};
use qf_syntax::ast::{BinaryOp, DeployDecl, Expr, ExprKind, Rule, UnaryOp};
use qf_syntax::diag::{Diagnostic, Suggestion, TextEdit};
use qf_syntax::span::Span;
use serde::{Deserialize, Serialize};

/// Metrics a contract can refer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    /// Peak number of occupied sites, auxiliaries included.
    Qubits,
    /// Critical-path duration of the whole plan.
    Latency,
    /// Native two-qubit gates after decomposition.
    TwoQubitGates,
    /// Number of layers of quantum operations (unit durations).
    Depth,
    /// Σ −ln(1 − eᵢ) under independent errors (a proxy, not fidelity).
    Risk,
    /// Every identity ends on the site where it started.
    PreserveLayout,
    /// All native gates.
    Gates,
    /// SWAPs inserted by routing.
    Swaps,
}

/// Value domain of a metric.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    Count,
    Time,
    Real,
    Bool,
}

impl Metric {
    pub const ALL: [Metric; 8] = [
        Metric::Qubits,
        Metric::Latency,
        Metric::TwoQubitGates,
        Metric::Depth,
        Metric::Risk,
        Metric::PreserveLayout,
        Metric::Gates,
        Metric::Swaps,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Metric::Qubits => "qubits",
            Metric::Latency => "latency",
            Metric::TwoQubitGates => "two_qubit_gates",
            Metric::Depth => "depth",
            Metric::Risk => "risk",
            Metric::PreserveLayout => "preserve_layout",
            Metric::Gates => "gates",
            Metric::Swaps => "swaps",
        }
    }

    pub fn from_name(s: &str) -> Option<Metric> {
        Metric::ALL.into_iter().find(|m| m.name() == s)
    }

    pub fn kind(self) -> MetricKind {
        match self {
            Metric::Latency => MetricKind::Time,
            Metric::Risk => MetricKind::Real,
            Metric::PreserveLayout => MetricKind::Bool,
            _ => MetricKind::Count,
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Metric::Qubits => {
                "peak number of sites holding state at once, auxiliaries included; a site holds state from its first use (or the start, if a qubit is placed there) to its last use (or the end, if a qubit remains there)"
            }
            Metric::Latency => {
                "duration of the critical path, including preparation, operations and measurement"
            }
            Metric::TwoQubitGates => "native two-qubit gates after decomposition",
            Metric::Depth => "layers of quantum operations with unit durations",
            Metric::Risk => {
                "Σ −ln(1 − eᵢ) under independent errors, unknown unless every operation used has a declared error rate; a proxy, not observed fidelity"
            }
            Metric::PreserveLayout => "every identity ends on the site where it started",
            Metric::Gates => "all native gates after decomposition",
            Metric::Swaps => "SWAP operations inserted by routing",
        }
    }
}

impl fmt::Display for Metric {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Measured metrics of a candidate plan. `None` = unknown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Metrics {
    pub qubits: u32,
    /// Picoseconds.
    pub latency: Option<u64>,
    pub two_qubit_gates: u32,
    pub depth: u32,
    pub risk: Option<f64>,
    pub preserve_layout: bool,
    pub gates: u32,
    /// SWAPs the router inserted. `None` when the count cannot be attributed:
    /// the verifier sees only the physical plan, where native decomposition and
    /// peephole simplification may have rewritten or cancelled them.
    pub swaps: Option<u32>,
    pub configures: u32,
}

impl Metrics {
    pub fn get(&self, m: Metric) -> Option<Value> {
        Some(match m {
            Metric::Qubits => Value::Int(i64::from(self.qubits)),
            Metric::Latency => Value::Time(self.latency?),
            Metric::TwoQubitGates => Value::Int(i64::from(self.two_qubit_gates)),
            Metric::Depth => Value::Int(i64::from(self.depth)),
            Metric::Risk => Value::Real(self.risk?),
            Metric::PreserveLayout => Value::Bool(self.preserve_layout),
            Metric::Gates => Value::Int(i64::from(self.gates)),
            Metric::Swaps => Value::Int(i64::from(self.swaps?)),
        })
    }

    /// Sort key for minimization (unknown values sort last).
    pub fn key(&self, m: Metric) -> f64 {
        match self.get(m) {
            Some(Value::Int(i)) => i as f64,
            Some(Value::Time(t)) => t as f64,
            Some(Value::Real(r)) => r,
            Some(Value::Bool(b)) => f64::from(u8::from(!b)),
            None => f64::INFINITY,
        }
    }
}

/// A resolved `place` directive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// Port label, with index for arrays (`data[2]`).
    pub label: String,
    pub qubit: u32,
    pub site: u32,
    #[serde(skip)]
    pub span: Span,
}

/// A `require` constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct Requirement {
    pub expr: Expr,
    pub text: String,
    pub span: Span,
}

/// A validated contract.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contract {
    pub places: Vec<Placement>,
    pub requires: Vec<Requirement>,
    pub prefers: Vec<(Metric, Span)>,
}

/// Three-valued truth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "value", content = "reason", rename_all = "snake_case")]
pub enum Truth {
    True,
    False,
    Unknown(String),
}

impl Truth {
    fn and(self, other: Truth) -> Truth {
        match (self, other) {
            (Truth::False, _) | (_, Truth::False) => Truth::False,
            (Truth::Unknown(r), _) | (_, Truth::Unknown(r)) => Truth::Unknown(r),
            _ => Truth::True,
        }
    }

    fn or(self, other: Truth) -> Truth {
        match (self, other) {
            (Truth::True, _) | (_, Truth::True) => Truth::True,
            (Truth::Unknown(r), _) | (_, Truth::Unknown(r)) => Truth::Unknown(r),
            _ => Truth::False,
        }
    }

    fn not(self) -> Truth {
        match self {
            Truth::True => Truth::False,
            Truth::False => Truth::True,
            u => u,
        }
    }
}

/// Outcome of one `require` on one candidate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequirementResult {
    pub text: String,
    pub truth: Truth,
}

fn source_text(src: &str, span: Span) -> String {
    src.get(span.range()).unwrap_or_default().trim().to_owned()
}

impl Contract {
    /// Validate the rules of a `deploy` against the elaborated module and fabric.
    pub fn from_deploy(
        deploy: &DeployDecl,
        src: &str,
        el: &Elaborated,
        fabric: &Fabric,
    ) -> (Contract, Vec<Diagnostic>) {
        let mut c = Contract::default();
        let mut diags = Vec::new();
        let mut by_site: BTreeMap<u32, Span> = BTreeMap::new();
        let mut by_label: BTreeMap<String, Span> = BTreeMap::new();
        for rule in &deploy.rules {
            match rule {
                Rule::Place {
                    label,
                    index,
                    site,
                    span,
                } => {
                    let key = match index {
                        None => label.name.clone(),
                        Some(e) => match const_index(e) {
                            Ok(i) => format!("{}[{i}]", label.name),
                            Err(msg) => {
                                diags.push(
                                    Diagnostic::error("E4003", msg)
                                        .with_primary(e.span, "expected a constant index"),
                                );
                                continue;
                            }
                        },
                    };
                    let Some(&qubit) = el.ports.get(&key) else {
                        let is_array = el
                            .ports
                            .keys()
                            .any(|k| k.starts_with(&format!("{}[", label.name)));
                        let mut d = Diagnostic::error(
                            "E4003",
                            format!("`{}` has no exported port `{key}`", el.circuit.name),
                        )
                        .with_primary(
                            label.span.to(index.as_ref().map_or(label.span, |e| e.span)),
                            "unknown port label",
                        )
                        .with_rule("§7.2 `place` accepts only labels exported with `@port`");
                        if is_array && index.is_none() {
                            d = d.with_note(format!(
                                "`{}` is an array; place one element, e.g. `{}[0]`",
                                label.name, label.name
                            ));
                        } else if !el.ports.is_empty() {
                            let known: Vec<&str> = el.ports.keys().map(String::as_str).collect();
                            d = d.with_note(format!("exported ports: {}", known.join(", ")));
                        }
                        diags.push(d);
                        continue;
                    };
                    if site.value >= u64::from(fabric.sites) {
                        diags.push(
                            Diagnostic::error(
                                "E4003",
                                format!("site {} does not exist in `{}`", site.value, fabric.name),
                            )
                            .with_primary(
                                site.span,
                                qf_syntax::diag::valid_range(
                                    "site",
                                    "sites",
                                    u64::from(fabric.sites),
                                ),
                            ),
                        );
                        continue;
                    }
                    let s = site.value as u32;
                    if let Some(prev) = by_site.insert(s, *span) {
                        diags.push(
                            Diagnostic::error(
                                "E4003",
                                format!("two labels are placed on site {s}"),
                            )
                            .with_primary(*span, "second placement")
                            .with_secondary(prev, "first placement"),
                        );
                        continue;
                    }
                    if let Some(prev) = by_label.insert(key.clone(), *span) {
                        diags.push(
                            Diagnostic::error("E4003", format!("`{key}` is placed twice"))
                                .with_primary(*span, "second placement")
                                .with_secondary(prev, "first placement"),
                        );
                        continue;
                    }
                    c.places.push(Placement {
                        label: key,
                        qubit,
                        site: s,
                        span: *span,
                    });
                }
                Rule::Require { expr, span } => {
                    if check_expr(expr, &mut diags, true) {
                        c.requires.push(Requirement {
                            expr: expr.clone(),
                            text: source_text(src, expr.span),
                            span: *span,
                        });
                    }
                }
                Rule::Prefer { metric, span } => match Metric::from_name(&metric.name) {
                    Some(m) if m.kind() == MetricKind::Bool => diags.push(
                        Diagnostic::error(
                            "E4004",
                            format!("`{m}` is a boolean metric and cannot be minimized"),
                        )
                        .with_primary(metric.span, "not an objective")
                        .with_note(format!("state it as a hard constraint: `require {m};`")),
                    ),
                    Some(m) => c.prefers.push((m, *span)),
                    None => diags.push(unknown_metric(&metric.name, metric.span)),
                },
            }
        }
        (c, diags)
    }

    /// Evaluate every `require` on a candidate.
    pub fn evaluate(&self, m: &Metrics) -> Vec<RequirementResult> {
        self.requires
            .iter()
            .map(|r| RequirementResult {
                text: r.text.clone(),
                truth: eval_truth(&r.expr, m),
            })
            .collect()
    }
}

fn unknown_metric(name: &str, span: Span) -> Diagnostic {
    let mut d = Diagnostic::error("E4004", format!("unknown metric `{name}`"))
        .with_primary(span, "not a contract metric")
        .with_note(format!(
            "metrics: {}",
            Metric::ALL
                .iter()
                .map(|m| m.name())
                .collect::<Vec<_>>()
                .join(", ")
        ))
        .with_rule("§7.2 contract metrics");
    if let Some(best) = Metric::ALL
        .iter()
        .find(|m| m.name().starts_with(&name[..name.len().min(3)]))
    {
        d = d.with_suggestion(Suggestion {
            message: format!("did you mean `{best}`?"),
            edits: vec![TextEdit {
                span,
                text: best.name().to_owned(),
            }],
            verified: false,
        });
    }
    d
}

/// Static check of a contract expression: names must be metrics.
fn check_expr(e: &Expr, diags: &mut Vec<Diagnostic>, top: bool) -> bool {
    match &e.kind {
        ExprKind::Name { name, index } => {
            if index.is_some() {
                diags.push(
                    Diagnostic::error("E1014", "metrics cannot be indexed")
                        .with_primary(e.span, "not an array"),
                );
                return false;
            }
            match Metric::from_name(&name.name) {
                Some(m) if top && m.kind() != MetricKind::Bool => {
                    diags.push(
                        Diagnostic::error("E1014", format!("`require {m};` needs a comparison"))
                            .with_primary(e.span, format!("`{m}` is not boolean"))
                            .with_note(format!("for example `require {m} <= …;`")),
                    );
                    false
                }
                Some(_) => true,
                None => {
                    diags.push(unknown_metric(&name.name, name.span));
                    false
                }
            }
        }
        ExprKind::Paren { inner } => check_expr(inner, diags, top),
        ExprKind::Unary { operand, .. } => check_expr(operand, diags, false),
        ExprKind::Binary { lhs, rhs, .. } => {
            let a = check_expr(lhs, diags, false);
            check_expr(rhs, diags, false) && a
        }
        _ => true,
    }
}

fn const_index(e: &Expr) -> Result<u64, String> {
    fn go(e: &Expr) -> Result<i64, String> {
        match &e.kind {
            ExprKind::Int { text } => text.parse().map_err(|_| "index out of range".to_owned()),
            ExprKind::Paren { inner } => go(inner),
            ExprKind::Binary { op, lhs, rhs } => {
                match const_binary(*op, Value::Int(go(lhs)?), Value::Int(go(rhs)?)) {
                    Ok(Value::Int(v)) => Ok(v),
                    _ => Err("index must be a non-negative integer constant".into()),
                }
            }
            _ => Err("`place` indices must be integer constants".into()),
        }
    }
    u64::try_from(go(e)?).map_err(|_| "index must be non-negative".into())
}

#[derive(Debug, Clone)]
enum V {
    Known(Value),
    Truth(Truth),
}

fn eval(e: &Expr, m: &Metrics) -> V {
    match &e.kind {
        ExprKind::Int { text } => V::Known(Value::Int(text.parse().unwrap_or(i64::MAX))),
        ExprKind::Decimal { text } => V::Known(Value::Real(text.parse().unwrap_or(f64::NAN))),
        ExprKind::Time(t) => match t.picoseconds() {
            Some(ps) => V::Known(Value::Time(ps)),
            None => V::Truth(Truth::Unknown(
                "time literal is not an integer number of picoseconds".into(),
            )),
        },
        ExprKind::Pi => V::Known(Value::Real(std::f64::consts::PI)),
        ExprKind::Bool { value } => V::Known(Value::Bool(*value)),
        ExprKind::Paren { inner } => eval(inner, m),
        ExprKind::Name { name, .. } => {
            let Some(metric) = Metric::from_name(&name.name) else {
                return V::Truth(Truth::Unknown(format!("unknown metric `{}`", name.name)));
            };
            match m.get(metric) {
                Some(v) => V::Known(v),
                None => V::Truth(Truth::Unknown(format!(
                    "`{metric}` is unknown for this plan ({})",
                    match metric {
                        Metric::Latency => "the fabric does not give every duration the plan needs",
                        Metric::Risk => {
                            "the fabric does not declare an error rate for every operation the plan uses"
                        }
                        Metric::Swaps => {
                            "routing SWAPs cannot be attributed from the physical plan alone"
                        }
                        _ => "no data",
                    }
                ))),
            }
        }
        ExprKind::Unary { op, operand } => match (op, eval(operand, m)) {
            (UnaryOp::Not, V::Known(Value::Bool(b))) => V::Known(Value::Bool(!b)),
            (UnaryOp::Not, V::Truth(t)) => V::Truth(t.not()),
            (UnaryOp::Neg, V::Known(Value::Int(i))) => V::Known(Value::Int(-i)),
            (UnaryOp::Neg, V::Known(Value::Real(r))) => V::Known(Value::Real(-r)),
            (_, V::Truth(t)) => V::Truth(t),
            _ => V::Truth(Truth::Unknown("ill-typed expression".into())),
        },
        ExprKind::Binary { op, lhs, rhs } => {
            let (a, b) = (eval(lhs, m), eval(rhs, m));
            match op {
                BinaryOp::And => V::Truth(as_truth(a).and(as_truth(b))),
                BinaryOp::Or => V::Truth(as_truth(a).or(as_truth(b))),
                _ => match (a, b) {
                    (V::Known(x), V::Known(y)) => match const_binary(*op, x, y) {
                        Ok(v) => V::Known(v),
                        Err(ConstError::Type(msg)) => V::Truth(Truth::Unknown(msg)),
                        Err(_) => V::Truth(Truth::Unknown("arithmetic error".into())),
                    },
                    (V::Truth(t @ Truth::Unknown(_)), _) | (_, V::Truth(t @ Truth::Unknown(_))) => {
                        V::Truth(t)
                    }
                    _ => V::Truth(Truth::Unknown("ill-typed expression".into())),
                },
            }
        }
    }
}

fn as_truth(v: V) -> Truth {
    match v {
        V::Truth(t) => t,
        V::Known(Value::Bool(true)) => Truth::True,
        V::Known(Value::Bool(false)) => Truth::False,
        V::Known(other) => {
            Truth::Unknown(format!("expected a boolean, found {}", other.type_name()))
        }
    }
}

/// Evaluate a constraint on a candidate's metrics.
pub fn eval_truth(e: &Expr, m: &Metrics) -> Truth {
    as_truth(eval(e, m))
}

/// If `e` is provably false for every plan, a reason. Only conjunctions of
/// `metric <= c` / `metric < c` / `metric == c` atoms are analysed, against
/// sound lower bounds.
pub fn proven_violation(e: &Expr, lower: &BTreeMap<Metric, Value>) -> Option<String> {
    match &e.kind {
        ExprKind::Paren { inner } => proven_violation(inner, lower),
        ExprKind::Binary {
            op: BinaryOp::And,
            lhs,
            rhs,
        } => proven_violation(lhs, lower).or_else(|| proven_violation(rhs, lower)),
        ExprKind::Binary {
            op: op @ (BinaryOp::Le | BinaryOp::Lt | BinaryOp::Eq),
            lhs,
            rhs,
        } => {
            let ExprKind::Name { name, .. } = &lhs.kind else {
                return None;
            };
            let metric = Metric::from_name(&name.name)?;
            let bound = *lower.get(&metric)?;
            let dummy = Metrics {
                qubits: 0,
                latency: None,
                two_qubit_gates: 0,
                depth: 0,
                risk: None,
                preserve_layout: true,
                gates: 0,
                swaps: None,
                configures: 0,
            };
            let V::Known(limit) = eval(rhs, &dummy) else {
                return None;
            };
            // `bound` is the smallest value any plan can reach: `<=`/`<` fail
            // when even the bound fails; `==` fails only when the bound exceeds it.
            let violated = match op {
                BinaryOp::Eq => const_binary(BinaryOp::Gt, bound, limit) == Ok(Value::Bool(true)),
                _ => const_binary(*op, bound, limit) == Ok(Value::Bool(false)),
            };
            match violated {
                true => Some(format!(
                    "every plan has `{metric}` ≥ {bound}, so `{metric} {} {limit}` cannot hold",
                    op.as_str()
                )),
                false => None,
            }
        }
        _ => None,
    }
}
