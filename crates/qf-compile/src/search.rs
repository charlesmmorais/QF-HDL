//! Candidate enumeration, evaluation and selection (manuscript §7.4 steps 3–6).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use qf_fabric::{EdgeFilter, Fabric};
use qf_ir::{Circuit, GateKind, Op, OpKind};
use qf_semantics::{Elaborated, Value};
use qf_syntax::diag::Diagnostic;
use qf_syntax::span::Span;
use serde::{Deserialize, Serialize};

use crate::contract::{Contract, Metric, Metrics, RequirementResult, Truth, proven_violation};
use crate::native::{Unrealizable, to_native};
use crate::peephole::simplify;
use crate::route::{Policy, RouteError, StrategyUse, route};
use crate::schedule::{Schedule, metrics, schedule, site_map};

/// Search options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// Enumerate all placements when there are at most this many.
    pub max_placements: usize,
    /// Restrict the policies (default: all that apply to the fabric).
    pub policies: Option<Vec<Policy>>,
    /// Maximum size of the reported Pareto set.
    pub max_pareto: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            max_placements: 5040,
            policies: None,
            max_pareto: 32,
        }
    }
}

/// Whether a candidate satisfies the hard constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Accepted,
    /// Some `require` could not be decided (W4002).
    Inconclusive,
    /// Some `require` is false.
    Rejected,
}

/// Summary of one evaluated candidate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub id: u32,
    pub policy: Policy,
    pub policy_label: String,
    /// Initial site of each logical qubit.
    pub placement: Vec<u32>,
    pub metrics: Metrics,
    pub requirements: Vec<RequirementResult>,
    pub status: Status,
}

/// The selected plan with everything needed to inspect and verify it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub candidate: Candidate,
    /// Native physical circuit over fabric sites.
    pub circuit: Circuit,
    pub initial_map: BTreeMap<String, u32>,
    pub final_map: BTreeMap<String, u32>,
    pub schedule: Schedule,
    pub strategies: Vec<StrategyUse>,
    pub assumptions: Vec<String>,
}

/// What the search covered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exploration {
    pub placements: usize,
    pub policies: usize,
    pub candidates: usize,
    /// Every placement under every policy was evaluated.
    pub exhaustive: bool,
}

/// Sound lower bounds used for quality labels and infeasibility proofs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LowerBounds {
    pub qubits: u32,
    /// Under gate-by-gate synthesis: each logical CX/CZ needs ≥ 1 native two-qubit gate.
    pub two_qubit_gates: u32,
}

/// Honest quality label of the result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Quality {
    /// The primary objective equals a proven lower bound, within the stated scope.
    Optimal {
        metric: Metric,
        value: f64,
        scope: String,
    },
    /// Best plan found; not a proof of optimality.
    BestFound { exhaustive: bool, note: String },
    /// The best plan has undecided hard constraints (W4002).
    Inconclusive { unknown: Vec<String> },
    /// No plan can satisfy the contract (E4001/E2001).
    ProvenInfeasible { reasons: Vec<String> },
    /// No plan in the explored space satisfies the contract (E4006); not a proof.
    NoPlanFound { note: String },
}

/// Result of synthesis.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Synthesis {
    pub schema: &'static str,
    pub module: String,
    pub fabric: String,
    /// The elaborated logical circuit (before any simplification).
    pub logical: Circuit,
    /// The validated contract the plan was synthesized for.
    #[serde(skip)]
    pub contract: Contract,
    pub plan: Option<Plan>,
    /// Best candidate of each policy, best first.
    pub alternatives: Vec<Candidate>,
    /// Non-dominated admissible candidates.
    pub pareto: Vec<Candidate>,
    pub exploration: Exploration,
    pub lower_bounds: LowerBounds,
    pub quality: Quality,
    pub objectives: Vec<Metric>,
    #[serde(skip)]
    pub diagnostics: Vec<Diagnostic>,
}

pub const SCHEMA: &str = "qf.synthesis.v1";

/// Default tie-breaking objectives after the contract's own.
const DEFAULT_OBJECTIVES: [Metric; 5] = [
    Metric::TwoQubitGates,
    Metric::Latency,
    Metric::Depth,
    Metric::Qubits,
    Metric::Risk,
];

fn count_two_qubit(ops: &[Op]) -> u32 {
    ops.iter()
        .map(|o| match &o.kind {
            OpKind::Gate {
                gate: GateKind::Cx | GateKind::Cz,
                ..
            } => 1,
            OpKind::If {
                then_ops, else_ops, ..
            } => count_two_qubit(then_ops) + count_two_qubit(else_ops),
            _ => 0,
        })
        .sum()
}

fn interactions(ops: &[Op], w: &mut BTreeMap<(u32, u32), u32>) {
    for o in ops {
        match &o.kind {
            OpKind::Gate { qubits, .. } if qubits.len() == 2 => {
                let k = (qubits[0].min(qubits[1]), qubits[0].max(qubits[1]));
                *w.entry(k).or_default() += 1;
            }
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                interactions(then_ops, w);
                interactions(else_ops, w);
            }
            _ => {}
        }
    }
}

/// Number of injective maps from `k` items into `n` slots, saturating.
fn arrangements(n: usize, k: usize) -> usize {
    if k > n {
        return 0;
    }
    (0..k).fold(1usize, |acc, i| acc.saturating_mul(n - i))
}

/// Initial placements to evaluate, and whether they are all of them.
fn placements(
    logical: &Circuit,
    fabric: &Fabric,
    fixed: &BTreeMap<u32, u32>,
    max: usize,
) -> (Vec<Vec<u32>>, bool) {
    let n = logical.qubits.len();
    let free_qubits: Vec<u32> = (0..n as u32).filter(|q| !fixed.contains_key(q)).collect();
    let used: BTreeSet<u32> = fixed.values().copied().collect();
    let free_sites: Vec<u32> = (0..fabric.sites).filter(|s| !used.contains(s)).collect();
    let base: Vec<u32> = (0..n as u32)
        .map(|q| fixed.get(&q).copied().unwrap_or(u32::MAX))
        .collect();

    if arrangements(free_sites.len(), free_qubits.len()) <= max {
        let mut out = Vec::new();
        let mut cur = base;
        let mut taken = vec![false; free_sites.len()];
        fn dfs(
            i: usize,
            fq: &[u32],
            fs: &[u32],
            taken: &mut [bool],
            cur: &mut Vec<u32>,
            out: &mut Vec<Vec<u32>>,
        ) {
            if i == fq.len() {
                out.push(cur.clone());
                return;
            }
            for (k, s) in fs.iter().enumerate() {
                if !taken[k] {
                    taken[k] = true;
                    cur[fq[i] as usize] = *s;
                    dfs(i + 1, fq, fs, taken, cur, out);
                    taken[k] = false;
                }
            }
        }
        dfs(0, &free_qubits, &free_sites, &mut taken, &mut cur, &mut out);
        return (out, true);
    }

    // Heuristic: greedy embedding of the interaction graph from every start site.
    let mut w = BTreeMap::new();
    interactions(&logical.ops, &mut w);
    let weight = |a: u32, b: u32| w.get(&(a.min(b), a.max(b))).copied().unwrap_or(0);
    let dist = fabric.distance_matrix(EdgeFilter::All);
    let mut order = free_qubits.clone();
    order.sort_by_key(|q| std::cmp::Reverse((0..n as u32).map(|r| weight(*q, r)).sum::<u32>()));
    let mut out = BTreeSet::new();
    for start in &free_sites {
        let mut cur = base.clone();
        let mut avail: BTreeSet<u32> = free_sites.iter().copied().collect();
        for (i, q) in order.iter().enumerate() {
            let site = if i == 0 && avail.contains(start) {
                *start
            } else {
                *avail
                    .iter()
                    .min_by_key(|s| {
                        (0..n as u32)
                            .filter(|r| cur[*r as usize] != u32::MAX)
                            .map(|r| {
                                u64::from(weight(*q, r))
                                    * u64::from(dist[**s as usize][cur[r as usize] as usize])
                            })
                            .sum::<u64>()
                    })
                    .expect("enough sites")
            };
            avail.remove(&site);
            cur[*q as usize] = site;
        }
        out.insert(cur);
    }
    (out.into_iter().collect(), false)
}

enum EvalError {
    Route(RouteError),
    Native(Unrealizable),
}

struct Evaluated {
    candidate: Candidate,
    plan: Option<Plan>,
}

fn evaluate(
    id: u32,
    logical: &Circuit,
    fabric: &Fabric,
    contract: &Contract,
    placement: &[u32],
    policy: Policy,
    keep_plan: bool,
) -> Result<Evaluated, EvalError> {
    let routed = route(logical, fabric, placement, policy).map_err(EvalError::Route)?;
    let mut circuit = routed.circuit;
    to_native(&mut circuit, fabric).map_err(EvalError::Native)?;
    circuit.ops = simplify(circuit.ops);
    let sched = schedule(&circuit, fabric);
    let m = metrics(
        &circuit,
        fabric,
        &sched,
        routed.peak_sites,
        routed.swaps,
        &routed.initial,
        &routed.final_sites,
    );
    let requirements = contract.evaluate(&m);
    let status = if requirements.iter().any(|r| r.truth == Truth::False) {
        Status::Rejected
    } else if requirements
        .iter()
        .any(|r| matches!(r.truth, Truth::Unknown(_)))
    {
        Status::Inconclusive
    } else {
        Status::Accepted
    };
    let candidate = Candidate {
        id,
        policy,
        policy_label: policy.label(),
        placement: placement.to_vec(),
        metrics: m,
        requirements,
        status,
    };
    let plan = keep_plan.then(|| {
        let names: Vec<String> = logical.qubits.iter().map(|q| q.name.clone()).collect();
        let mut assumptions: Vec<String> = routed.assumptions.into_iter().collect();
        let (_, unrated) = crate::schedule::risk(&circuit, fabric);
        if !unrated.is_empty() {
            assumptions.push(format!(
                "risk counts capabilities without a declared error rate as error-free: {}",
                unrated.join(", ")
            ));
        }
        if sched.unit {
            assumptions.push(format!(
                "schedule uses unit durations; missing durations: {}",
                sched.missing_durations.join(", ")
            ));
        }
        Plan {
            candidate: candidate.clone(),
            circuit,
            initial_map: site_map(&names, &routed.initial),
            final_map: site_map(&names, &routed.final_sites),
            schedule: sched,
            strategies: routed.strategies,
            assumptions,
        }
    });
    Ok(Evaluated { candidate, plan })
}

fn compare(a: &Candidate, b: &Candidate, objectives: &[Metric]) -> Ordering {
    a.status.cmp(&b.status).then_with(|| {
        for m in objectives {
            match a.metrics.key(*m).total_cmp(&b.metrics.key(*m)) {
                Ordering::Equal => {}
                o => return o,
            }
        }
        a.id.cmp(&b.id)
    })
}

fn dominates(a: &Metrics, b: &Metrics) -> bool {
    const AXES: [Metric; 6] = [
        Metric::TwoQubitGates,
        Metric::Latency,
        Metric::Depth,
        Metric::Qubits,
        Metric::Risk,
        Metric::PreserveLayout,
    ];
    let le = AXES.iter().all(|m| a.key(*m) <= b.key(*m));
    let lt = AXES.iter().any(|m| a.key(*m) < b.key(*m));
    le && lt
}

/// Run the Adaptive Synthesis Engine for one module instance on one fabric.
pub fn synthesize(
    el: &Elaborated,
    fabric: &Fabric,
    contract: &Contract,
    opts: &Options,
) -> Synthesis {
    let mut logical = el.circuit.clone();
    logical.ops = simplify(logical.ops);
    let n = logical.qubits.len();

    let lower = LowerBounds {
        qubits: n as u32,
        two_qubit_gates: count_two_qubit(&logical.ops),
    };
    let mut objectives: Vec<Metric> = contract.prefers.iter().map(|(m, _)| *m).collect();
    for m in DEFAULT_OBJECTIVES {
        if !objectives.contains(&m) {
            objectives.push(m);
        }
    }
    let mut out = Synthesis {
        schema: SCHEMA,
        module: el.circuit.name.clone(),
        fabric: fabric.name.clone(),
        logical: el.circuit.clone(),
        contract: contract.clone(),
        plan: None,
        alternatives: vec![],
        pareto: vec![],
        exploration: Exploration {
            placements: 0,
            policies: 0,
            candidates: 0,
            exhaustive: false,
        },
        lower_bounds: lower.clone(),
        quality: Quality::NoPlanFound {
            note: String::new(),
        },
        objectives: objectives.clone(),
        diagnostics: vec![],
    };

    // Provable infeasibility first (steps 1–2).
    let mut reasons = Vec::new();
    if n > fabric.sites as usize {
        let msg = format!(
            "`{}` needs {n} qubits but `{}` has {} sites",
            el.circuit.name, fabric.name, fabric.sites
        );
        out.diagnostics.push(
            Diagnostic::error("E2001", msg.clone())
                .with_primary(fabric.span, "not enough sites")
                .with_rule("§6.2 interaction without viable realization"),
        );
        reasons.push(msg);
    }
    let lb_values: BTreeMap<Metric, Value> = [
        (Metric::Qubits, Value::Int(i64::from(lower.qubits))),
        (Metric::Swaps, Value::Int(0)),
        (Metric::Gates, Value::Int(0)),
    ]
    .into_iter()
    .collect();
    for r in &contract.requires {
        if let Some(why) = proven_violation(&r.expr, &lb_values) {
            out.diagnostics.push(
                Diagnostic::error("E4001", format!("`require {}` cannot be satisfied", r.text))
                    .with_primary(r.span, "provably violated")
                    .with_note(why.clone())
                    .with_rule("§7.2 hard constraints"),
            );
            reasons.push(why);
        }
    }
    if !reasons.is_empty() {
        out.quality = Quality::ProvenInfeasible { reasons };
        return out;
    }

    // Enumerate and evaluate (steps 3–5).
    let fixed: BTreeMap<u32, u32> = contract.places.iter().map(|p| (p.qubit, p.site)).collect();
    let (places, exhaustive) = placements(&logical, fabric, &fixed, opts.max_placements);
    let policies = opts
        .policies
        .clone()
        .unwrap_or_else(|| Policy::all_for(fabric));
    let mut cands: Vec<Candidate> = Vec::with_capacity(places.len() * policies.len());
    let mut first_error: Option<EvalError> = None;
    for p in &places {
        for pol in &policies {
            let id = cands.len() as u32;
            match evaluate(id, &logical, fabric, contract, p, *pol, false) {
                Ok(e) => cands.push(e.candidate),
                Err(e) => {
                    first_error.get_or_insert(e);
                }
            }
        }
    }
    out.exploration = Exploration {
        placements: places.len(),
        policies: policies.len(),
        candidates: cands.len(),
        exhaustive,
    };

    if cands.is_empty() {
        let (msg, span) = match first_error {
            Some(EvalError::Native(u)) => (u.what, u.span),
            Some(EvalError::Route(r)) => (r.message, r.span),
            None => ("no candidate placement exists".to_owned(), None),
        };
        let at = span.map_or(fabric.span, |s| Span::new(s.start as usize, s.end as usize));
        out.diagnostics.push(
            Diagnostic::error("E2001", msg.clone())
                .with_primary(at, format!("no viable realization on `{}`", fabric.name))
                .with_rule("§6.2 interaction without viable realization"),
        );
        out.quality = Quality::ProvenInfeasible { reasons: vec![msg] };
        return out;
    }

    // Order (step 6).
    cands.sort_by(|a, b| compare(a, b, &objectives));
    let mut seen = BTreeSet::new();
    out.alternatives = cands
        .iter()
        .filter(|c| seen.insert(c.policy))
        .cloned()
        .collect();
    let admissible: Vec<&Candidate> = cands
        .iter()
        .filter(|c| c.status != Status::Rejected)
        .collect();
    let mut pareto: Vec<Candidate> = Vec::new();
    for c in &admissible {
        if admissible.iter().any(|o| dominates(&o.metrics, &c.metrics)) {
            continue;
        }
        if pareto.iter().any(|p| p.metrics == c.metrics) {
            continue;
        }
        pareto.push((*c).clone());
        if pareto.len() >= opts.max_pareto {
            break;
        }
    }
    out.pareto = pareto;

    let best = cands[0].clone();
    if best.status == Status::Rejected {
        let failed: Vec<String> = best
            .requirements
            .iter()
            .filter(|r| r.truth == Truth::False)
            .map(|r| format!("`{}`", r.text))
            .collect();
        let scope = if exhaustive {
            format!(
                "all {} placements × {} policies",
                places.len(),
                policies.len()
            )
        } else {
            format!(
                "{} heuristic placements × {} policies",
                places.len(),
                policies.len()
            )
        };
        let note = format!(
            "explored {scope}; the closest candidate violates {}",
            failed.join(", ")
        );
        // `evaluate` returns one result per `require`, in declaration order:
        // point at the constraints the closest candidate actually violates.
        let mut violated = contract
            .requires
            .iter()
            .zip(&best.requirements)
            .filter(|(_, r)| r.truth == Truth::False)
            .map(|(req, _)| req.span);
        let primary = violated.next().unwrap_or(fabric.span);
        let mut diagnostic = Diagnostic::error(
            "E4006",
            "no plan satisfies the hard constraints in the explored space",
        )
        .with_primary(primary, "not met by the closest candidate");
        for span in violated {
            diagnostic = diagnostic.with_secondary(span, "also not met");
        }
        out.diagnostics.push(
            diagnostic
                .with_note(note.clone())
                .with_note("other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility")
                .with_rule("§7.2 absence of a heuristic solution does not prove infeasibility"),
        );
        out.quality = Quality::NoPlanFound { note };
        return out;
    }

    // Rebuild the chosen plan in full (deterministic).
    let plan = evaluate(
        best.id,
        &logical,
        fabric,
        contract,
        &best.placement,
        best.policy,
        true,
    )
    .ok()
    .and_then(|e| e.plan)
    .map(|mut p| {
        p.candidate = best.clone();
        p
    });

    out.quality = if best.status == Status::Inconclusive {
        let unknown: Vec<String> = best
            .requirements
            .iter()
            .filter_map(|r| match &r.truth {
                Truth::Unknown(why) => Some(format!("`{}`: {why}", r.text)),
                _ => None,
            })
            .collect();
        for (r, res) in contract.requires.iter().zip(&best.requirements) {
            if let Truth::Unknown(why) = &res.truth {
                out.diagnostics.push(
                    Diagnostic::warning("W4002", format!("`require {}` cannot be verified", r.text))
                        .with_primary(r.span, "not verifiable")
                        .with_note(why.clone())
                        .with_note("the result is inconclusive and is not accepted as a verified plan for this contract")
                        .with_rule("§7.2 missing information makes the result inconclusive"),
                );
            }
        }
        Quality::Inconclusive { unknown }
    } else {
        let primary = objectives[0];
        let bound = match primary {
            Metric::Qubits => Some((
                f64::from(lower.qubits),
                "no plan uses fewer sites than the module has qubits",
            )),
            Metric::TwoQubitGates => Some((
                f64::from(lower.two_qubit_gates),
                "gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate",
            )),
            Metric::Swaps => Some((0.0, "zero is a lower bound")),
            _ => None,
        };
        match bound {
            Some((b, scope)) if best.metrics.key(primary) <= b => Quality::Optimal {
                metric: primary,
                value: b,
                scope: scope.into(),
            },
            _ => Quality::BestFound {
                exhaustive,
                note: if exhaustive {
                    format!(
                        "best of all {} placements × {} policies; optimality beyond these strategies is not claimed",
                        places.len(),
                        policies.len()
                    )
                } else {
                    format!(
                        "best of {} heuristic placements × {} policies",
                        places.len(),
                        policies.len()
                    )
                },
            },
        }
    };
    out.plan = plan;
    out
}
