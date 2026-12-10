//! # qf-verify — independent plan verification
//!
//! A synthesis plan is only a *candidate*. This crate re-checks it without
//! reusing any of the compiler's routing, decomposition or scheduling logic
//! (manuscript §7.4 step 7: “heuristics cannot promote unverified candidates
//! to VerifiedPlan”):
//!
//! * **structure** — native operations only, two-qubit operations on edges
//!   that are active at that point, reconfiguration only of declared couplers,
//!   `place` directives respected, consistent site maps;
//! * **resources** — every metric the contract can name is recomputed from
//!   the physical plan and the fabric (gate counts, layout preservation,
//!   site occupancy, depth, latency, risk) and compared with the plan's
//!   claim; the schedule is re-timed without site overlaps. `swaps` cannot be
//!   attributed from the physical plan, so the verifier treats it as unknown;
//! * **contract** — every `require` re-evaluated on the recomputed metrics,
//!   never on a value taken from the compiler;
//! * **semantics** — logical and physical circuits compared as quantum
//!   instruments: every input qubit is maximally entangled with a reference
//!   (Choi state), every measurement branch is enumerated, and for each
//!   logical outcome the unnormalized state of outputs and references must
//!   agree within a declared floating-point tolerance. Comparing these
//!   states preserves correlations with external systems, which comparing
//!   distributions alone would not. It is a numerical check within resource
//!   limits, not a symbolic proof.
//!
//! [`VerifiedPlan`] can be constructed only here, and only when every check
//! passes and every hard constraint is decided true.

mod equivalence;

use std::collections::BTreeMap;

use qf_compile::contract::{Contract, Metrics, RequirementResult, Truth};
use qf_compile::{Plan, Status};
use qf_fabric::{CONFIGURE, Edge, Fabric, MEASURE, RESET};
use qf_ir::{Circuit, GateKind, Op, OpKind, Output};
use serde::{Deserialize, Serialize};

pub use equivalence::Limits;

/// Schema of the verification report.
pub const SCHEMA: &str = "qf.verify.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    /// Could not be decided (budget, missing data).
    Undecided,
}

/// One verification check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Verified,
    Failed,
    Inconclusive,
}

/// Full verification report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub schema: String,
    pub verdict: Verdict,
    pub checks: Vec<Check>,
    /// Metrics recomputed by the verifier.
    pub recomputed: RecomputedMetrics,
    pub requirements: Vec<RequirementResult>,
    pub assumptions: Vec<String>,
    pub method: String,
}

/// Metrics the verifier recomputes on its own. `swaps` is absent on purpose:
/// routing SWAPs cannot be told apart from program SWAPs, or recounted after
/// decomposition and simplification, using the physical plan alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecomputedMetrics {
    pub qubits: u32,
    pub two_qubit_gates: u32,
    pub gates: u32,
    pub configures: u32,
    pub depth: u32,
    pub latency: Option<u64>,
    pub risk: Option<f64>,
    pub preserve_layout: bool,
}

/// A plan that passed every check. Constructible only by [`verify`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VerifiedPlan {
    plan: Plan,
    report: Report,
}

impl VerifiedPlan {
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    pub fn into_parts(self) -> (Plan, Report) {
        (self.plan, self.report)
    }
}

/// Outcome of [`verify`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum Outcome {
    Verified(Box<VerifiedPlan>),
    Rejected(Report),
}

impl Outcome {
    pub fn report(&self) -> &Report {
        match self {
            Outcome::Verified(v) => &v.report,
            Outcome::Rejected(r) => r,
        }
    }

    pub fn is_verified(&self) -> bool {
        matches!(self, Outcome::Verified(_))
    }
}

struct Checks(Vec<Check>);

impl Checks {
    fn push(&mut self, name: &str, result: Result<String, String>) {
        let (status, detail) = match result {
            Ok(d) => (CheckStatus::Pass, d),
            Err(d) => (CheckStatus::Fail, d),
        };
        self.0.push(Check {
            name: name.into(),
            status,
            detail,
        });
    }

    fn undecided(&mut self, name: &str, detail: String) {
        self.0.push(Check {
            name: name.into(),
            status: CheckStatus::Undecided,
            detail,
        });
    }
}

/// Verify `plan` (from `qf-compile`) for `logical` on `fabric` under `contract`.
pub fn verify(
    logical: &Circuit,
    plan: &Plan,
    fabric: &Fabric,
    contract: &Contract,
    limits: &Limits,
) -> Outcome {
    let mut checks = Checks(Vec::new());
    let phys = &plan.circuit;
    let names: Vec<&str> = logical.qubits.iter().map(|q| q.name.as_str()).collect();

    // ── site maps ───────────────────────────────────────────────────────────
    let maps = site_maps(&names, plan, fabric);
    checks.push(
        "site maps",
        maps.as_ref()
            .map(|_| "initial and final maps are injective and within the fabric".into())
            .map_err(Clone::clone),
    );

    // ── structure ───────────────────────────────────────────────────────────
    checks.push("native operations", native_ops(&phys.ops, fabric));
    checks.push("connectivity", connectivity(phys, fabric));
    checks.push("placement", placement(contract, plan, logical));
    checks.push("register shape", shape(logical, phys, fabric));

    // ── resources ───────────────────────────────────────────────────────────
    let (two, gates, configures) = counts(&phys.ops);
    let preserve_layout = plan.initial_map == plan.final_map;
    let claimed = &plan.candidate.metrics;
    checks.push(
        "gate counts",
        if (two, gates, configures) == (claimed.two_qubit_gates, claimed.gates, claimed.configures) {
            Ok(format!("{two} two-qubit gates, {gates} gates, {configures} reconfigurations"))
        } else {
            Err(format!(
                "plan claims ({}, {}, {}) two-qubit/gates/configures; recount gives ({two}, {gates}, {configures})",
                claimed.two_qubit_gates, claimed.gates, claimed.configures
            ))
        },
    );
    checks.push(
        "layout claim",
        if preserve_layout == claimed.preserve_layout {
            Ok(format!("preserve_layout = {preserve_layout}"))
        } else {
            Err("preserve_layout claim does not match the site maps".into())
        },
    );
    let latency = critical_path(phys, &|k| duration_of(k, fabric));
    match &latency {
        Ok(Some(t)) if Some(*t) == claimed.latency => {
            checks.push("timing", Ok(format!("critical path re-timed at {t} ps")))
        }
        Ok(Some(t)) => checks.push(
            "timing",
            Err(format!(
                "plan claims {:?} ps, re-timing gives {t} ps",
                claimed.latency
            )),
        ),
        // Nothing is claimed; a `require` on latency is reported as undecided below.
        Ok(None) if claimed.latency.is_none() => checks.push(
            "timing",
            Ok(
                "the fabric does not give every duration the plan needs; no latency is claimed"
                    .into(),
            ),
        ),
        Ok(None) => checks.push(
            "timing",
            Err("plan claims a latency but durations are missing".into()),
        ),
        Err(e) => checks.push("timing", Err(e.clone())),
    }
    checks.push("schedule", schedule_consistency(plan, fabric));

    let depth = critical_path(phys, &|k| {
        Ok(Some(u64::from(!matches!(k, OpKind::Discard { .. }))))
    })
    .ok()
    .flatten()
    .map_or(u32::MAX, |d| u32::try_from(d).unwrap_or(u32::MAX));
    checks.push(
        "depth",
        if depth == claimed.depth {
            Ok(format!("{depth} layers with unit durations"))
        } else {
            Err(format!(
                "plan claims depth {}, recount gives {depth}",
                claimed.depth
            ))
        },
    );
    let qubits = match &maps {
        Ok((initial, fin)) => live_sites(phys, initial, fin),
        // Without valid maps, occupancy is bounded by the register.
        Err(_) => fabric.sites,
    };
    checks.push(
        "occupancy",
        if qubits == claimed.qubits {
            Ok(format!("at most {qubits} sites hold state at once"))
        } else {
            Err(format!(
                "plan claims {} sites at peak, recount gives {qubits}",
                claimed.qubits
            ))
        },
    );
    // The relative tolerance absorbs only a different summation order.
    let (risk, unrated) = error_proxy(phys, fabric);
    checks.push(
        "risk",
        match (risk, claimed.risk) {
            (Some(r), Some(c)) if (r - c).abs() <= 1e-12 * r.abs().max(1.0) => {
                Ok(format!("Σ −ln(1 − e) = {r:.6e}"))
            }
            (None, None) => Ok(format!(
                "unknown: no declared error rate for {}",
                unrated.join(", ")
            )),
            (r, c) => Err(format!("plan claims risk {c:?}, recomputation gives {r:?}")),
        },
    );

    // ── contract ────────────────────────────────────────────────────────────
    // Every metric comes from the recomputation above; none from the plan.
    let recomputed = Metrics {
        qubits,
        latency: latency.clone().ok().flatten(),
        two_qubit_gates: two,
        depth,
        risk,
        preserve_layout,
        gates,
        swaps: None,
        configures,
    };
    let requirements = contract.evaluate(&recomputed);
    for r in &requirements {
        match &r.truth {
            Truth::True => checks.push(
                &format!("require {}", r.text),
                Ok("holds on recomputed metrics".into()),
            ),
            Truth::False => checks.push(
                &format!("require {}", r.text),
                Err("violated on recomputed metrics".into()),
            ),
            Truth::Unknown(why) => checks.undecided(&format!("require {}", r.text), why.clone()),
        }
    }

    // ── semantics ───────────────────────────────────────────────────────────
    let mut assumptions = vec![
        format!(
            "ideal operations (no noise); equivalence is numerical (FP64), with absolute tolerance {:e} on branch probabilities and conditional Choi states",
            equivalence::TOL
        ),
        "fabric sites not holding a qubit start in |0⟩".to_owned(),
    ];
    match &maps {
        Ok((initial, fin)) => match equivalence::check(logical, phys, initial, fin, limits) {
            equivalence::Result::Equivalent { branches, refs } => checks.push(
                "instrument equivalence",
                Ok(format!("{branches} logical branches compared with {refs} reference qubit(s) entangled with the inputs")),
            ),
            equivalence::Result::Different(why) => checks.push("instrument equivalence", Err(why)),
            equivalence::Result::TooLarge(why) => checks.undecided("instrument equivalence", why),
        },
        Err(_) => checks.undecided("instrument equivalence", "site maps are invalid".into()),
    }
    if plan.assumptions.iter().any(|a| a.contains("|0⟩")) {
        assumptions.push("clean transfers rely on unused sites being |0⟩; the equivalence check models exactly that".into());
    }

    let failed = checks.0.iter().any(|c| c.status == CheckStatus::Fail);
    let undecided = checks.0.iter().any(|c| c.status == CheckStatus::Undecided);
    let verdict = if failed {
        Verdict::Failed
    } else if undecided || plan.candidate.status != Status::Accepted {
        Verdict::Inconclusive
    } else {
        Verdict::Verified
    };
    let report = Report {
        schema: SCHEMA.into(),
        verdict,
        checks: checks.0,
        recomputed: RecomputedMetrics {
            qubits,
            two_qubit_gates: two,
            gates,
            configures,
            depth,
            latency: recomputed.latency,
            risk,
            preserve_layout,
        },
        requirements,
        assumptions,
        method: "independent re-check: structure, timing and every contract metric except `swaps` \
                 recomputed from the physical plan and the fabric; numerical equivalence check by \
                 enumeration of every measurement branch on the Choi state (inputs entangled with \
                 references), within the declared resource limits and floating-point tolerance"
            .into(),
    };
    match verdict {
        Verdict::Verified => Outcome::Verified(Box::new(VerifiedPlan {
            plan: plan.clone(),
            report,
        })),
        _ => Outcome::Rejected(report),
    }
}

type Maps = (Vec<u32>, Vec<u32>);

fn site_maps(names: &[&str], plan: &Plan, fabric: &Fabric) -> Result<Maps, String> {
    let mut initial = Vec::with_capacity(names.len());
    let mut fin = Vec::with_capacity(names.len());
    for n in names {
        let (Some(i), Some(f)) = (plan.initial_map.get(*n), plan.final_map.get(*n)) else {
            return Err(format!("qubit `{n}` is missing from the site maps"));
        };
        if *i >= fabric.sites || *f >= fabric.sites {
            return Err(format!("qubit `{n}` is mapped outside the fabric"));
        }
        initial.push(*i);
        fin.push(*f);
    }
    for (label, m) in [("initial", &initial), ("final", &fin)] {
        let mut sorted = m.clone();
        sorted.sort_unstable();
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return Err(format!("the {label} map sends two qubits to the same site"));
        }
    }
    Ok((initial, fin))
}

fn native_ops(ops: &[Op], fabric: &Fabric) -> Result<String, String> {
    fn go(ops: &[Op], f: &Fabric, n: &mut usize) -> Result<(), String> {
        for op in ops {
            *n += 1;
            match &op.kind {
                OpKind::Gate { gate, .. } if !f.supports_gate(*gate) => {
                    return Err(format!(
                        "gate `{}` is not native to `{}`",
                        gate.name(),
                        f.name
                    ));
                }
                OpKind::Measure { .. } if !f.supports(MEASURE) => {
                    return Err("`measure` is not native".into());
                }
                OpKind::Reset { .. } if !f.supports(RESET) => {
                    return Err("`reset` is not native".into());
                }
                OpKind::If {
                    then_ops, else_ops, ..
                } => {
                    go(then_ops, f, n)?;
                    go(else_ops, f, n)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    let mut n = 0;
    go(ops, fabric, &mut n)?;
    Ok(format!(
        "all {n} operations are native to `{}`",
        fabric.name
    ))
}

fn connectivity(c: &Circuit, fabric: &Fabric) -> Result<String, String> {
    fn go(
        ops: &[Op],
        f: &Fabric,
        active: &mut qf_fabric::ActiveSet,
        in_branch: bool,
        n: &mut usize,
    ) -> Result<(), String> {
        for op in ops {
            match &op.kind {
                OpKind::Gate { gate, qubits, .. } if qubits.len() == 2 => {
                    if !f.adjacent(qubits[0], qubits[1], active) {
                        return Err(format!(
                            "{} on sites {} and {}, which are not connected at that point",
                            gate.name(),
                            qubits[0],
                            qubits[1]
                        ));
                    }
                    *n += 1;
                }
                OpKind::Configure { a, b, on } => {
                    if in_branch {
                        return Err(
                            "reconfiguration under classical control is outside the verified model"
                                .into(),
                        );
                    }
                    let e = Edge::new(*a, *b);
                    if f.coupler(e).is_none() {
                        return Err(format!("E2002: coupler {e} does not exist in `{}`", f.name));
                    }
                    active.set(e, *on);
                }
                OpKind::If {
                    then_ops, else_ops, ..
                } => {
                    let mut a = active.clone();
                    go(then_ops, f, &mut a, true, n)?;
                    let mut b = active.clone();
                    go(else_ops, f, &mut b, true, n)?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    let mut active = fabric.initial_active();
    let mut n = 0;
    go(&c.ops, fabric, &mut active, false, &mut n)?;
    Ok(format!("{n} two-qubit operations act on active edges"))
}

fn placement(contract: &Contract, plan: &Plan, logical: &Circuit) -> Result<String, String> {
    for p in &contract.places {
        let name = &logical.qubits[p.qubit as usize].name;
        match plan.initial_map.get(name) {
            Some(s) if *s == p.site => {}
            other => {
                return Err(format!(
                    "`place {} at {}` not respected (initial site {other:?})",
                    p.label, p.site
                ));
            }
        }
    }
    Ok(format!(
        "{} placement directive(s) respected",
        contract.places.len()
    ))
}

fn shape(logical: &Circuit, phys: &Circuit, fabric: &Fabric) -> Result<String, String> {
    if phys.qubits.len() != fabric.sites as usize {
        return Err(format!(
            "physical register has {} qubits, fabric has {} sites",
            phys.qubits.len(),
            fabric.sites
        ));
    }
    if phys.bits.len() < logical.bits.len() || phys.bits[..logical.bits.len()] != logical.bits[..] {
        return Err("physical classical bits do not extend the logical ones".into());
    }
    match (&logical.output, &phys.output) {
        (Output::Bits(a), Output::Bits(b)) if a == b => {}
        (Output::Qubits(a), Output::Qubits(b)) if a.len() == b.len() => {}
        (Output::None, Output::None) => {}
        _ => return Err("outputs differ in kind or size".into()),
    }
    Ok(format!(
        "{} sites, {} bits ({} logical)",
        phys.qubits.len(),
        phys.bits.len(),
        logical.bits.len()
    ))
}

fn counts(ops: &[Op]) -> (u32, u32, u32) {
    let mut t = (0, 0, 0);
    for op in ops {
        match &op.kind {
            OpKind::Gate { gate, .. } => {
                t.1 += 1;
                if gate.arity() == 2 {
                    t.0 += 1;
                }
            }
            OpKind::Configure { .. } => t.2 += 1,
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                for c in [counts(then_ops), counts(else_ops)] {
                    t = (t.0 + c.0, t.1 + c.1, t.2 + c.2);
                }
            }
            _ => {}
        }
    }
    t
}

fn duration_of(op: &OpKind, fabric: &Fabric) -> Result<Option<u64>, String> {
    let cap = match op {
        OpKind::Gate { gate, .. } => gate.capability(),
        OpKind::Measure { .. } => MEASURE,
        OpKind::Reset { .. } => RESET,
        OpKind::Configure { .. } => CONFIGURE,
        OpKind::Discard { .. } => return Ok(Some(0)),
        OpKind::If { .. } => return Err("internal: `if` has no direct duration".into()),
    };
    Ok(fabric.duration(cap))
}

/// Duration of one operation; `None` = unknown.
type Duration<'a> = dyn Fn(&OpKind) -> Result<Option<u64>, String> + 'a;

/// Independent critical path: resource-constrained ASAP over sites and bits.
/// With the fabric's durations it re-times the plan; with unit durations it
/// gives the depth.
fn critical_path(c: &Circuit, dur: &Duration<'_>) -> Result<Option<u64>, String> {
    fn sites(op: &Op, out: &mut Vec<u32>) {
        match &op.kind {
            OpKind::If {
                then_ops, else_ops, ..
            } => then_ops.iter().chain(else_ops).for_each(|o| sites(o, out)),
            k => out.extend(k.qubits()),
        }
    }
    fn go(
        ops: &[Op],
        dur: &Duration<'_>,
        free: &mut BTreeMap<u32, u64>,
        bits: &mut BTreeMap<u32, u64>,
        floor: u64,
    ) -> Result<Option<u64>, String> {
        let mut end = floor;
        for op in ops {
            let t = match &op.kind {
                OpKind::If {
                    cond,
                    then_ops,
                    else_ops,
                } => {
                    let mut read = Vec::new();
                    cond.bits_read(&mut read);
                    let mut s = Vec::new();
                    sites(op, &mut s);
                    let start = read
                        .iter()
                        .map(|b| bits.get(b).copied().unwrap_or(0))
                        .chain(s.iter().map(|q| free.get(q).copied().unwrap_or(0)))
                        .fold(floor, u64::max);
                    let mut best = start;
                    for block in [then_ops, else_ops] {
                        let mut fr = free.clone();
                        for q in &s {
                            fr.insert(*q, start);
                        }
                        let mut bs = bits.clone();
                        let Some(e) = go(block, dur, &mut fr, &mut bs, start)? else {
                            return Ok(None);
                        };
                        best = best.max(e);
                    }
                    for q in s {
                        free.insert(q, best);
                    }
                    best
                }
                k => {
                    let Some(d) = dur(k)? else {
                        return Ok(None);
                    };
                    let qs = k.qubits();
                    let mut start = qs
                        .iter()
                        .map(|q| free.get(q).copied().unwrap_or(0))
                        .fold(floor, u64::max);
                    if let OpKind::Measure { bit, .. } = k {
                        start = start.max(bits.get(bit).copied().unwrap_or(0));
                    }
                    let e = start + d;
                    for q in qs {
                        free.insert(q, e);
                    }
                    if let OpKind::Measure { bit, .. } = k {
                        bits.insert(*bit, e);
                    }
                    e
                }
            };
            end = end.max(t);
        }
        Ok(Some(end))
    }
    go(&c.ops, dur, &mut BTreeMap::new(), &mut BTreeMap::new(), 0)
}

/// Peak number of sites holding state at once, recounted from the plan.
///
/// A site holds state over `[first use, last use]`, extended to the start
/// when `initial` places a qubit on it and to the end when `fin` leaves one
/// there (unless its last use discards it). Reconfiguration is not a use.
/// Sites touched inside an `if` are used at the position of the `if`.
fn live_sites(c: &Circuit, initial: &[u32], fin: &[u32]) -> u32 {
    fn touch(op: &Op, out: &mut Vec<u32>) {
        match &op.kind {
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                for o in then_ops.iter().chain(else_ops) {
                    touch(o, out);
                }
            }
            OpKind::Configure { .. } => {}
            k => out.extend(k.qubits()),
        }
    }
    let end = c.ops.len() + 1;
    let mut first: BTreeMap<u32, usize> = initial.iter().map(|s| (*s, 0)).collect();
    let mut last: BTreeMap<u32, (usize, bool)> = initial.iter().map(|s| (*s, (0, false))).collect();
    for (i, op) in c.ops.iter().enumerate() {
        let mut sites = Vec::new();
        touch(op, &mut sites);
        let discards = matches!(op.kind, OpKind::Discard { .. });
        for s in sites {
            first.entry(s).or_insert(i + 1);
            last.insert(s, (i + 1, discards));
        }
    }
    for s in fin {
        if matches!(last.get(s), Some((_, false))) {
            last.insert(*s, (end, false));
        }
    }
    // Sweep: +1 where an interval opens, −1 just after it closes.
    let mut events: Vec<(usize, i32)> = Vec::new();
    for (s, a) in &first {
        let (b, _) = last[s];
        events.push((*a, 1));
        events.push((b + 1, -1));
    }
    events.sort_unstable_by_key(|(t, d)| (*t, *d));
    let (mut live, mut peak) = (0i32, 0i32);
    for (_, d) in events {
        live += d;
        peak = peak.max(live);
    }
    u32::try_from(peak).unwrap_or(0)
}

/// The risk proxy Σ −ln(1 − e) recomputed from the fabric's error rates over
/// every operation (both branches of an `if`). Unknown unless every
/// capability used has a declared rate; the second value lists those without.
fn error_proxy(c: &Circuit, fabric: &Fabric) -> (Option<f64>, Vec<String>) {
    fn go(ops: &[Op], fabric: &Fabric, sum: &mut f64, unrated: &mut Vec<String>) {
        for op in ops {
            let cap = match &op.kind {
                OpKind::If {
                    then_ops, else_ops, ..
                } => {
                    go(then_ops, fabric, sum, unrated);
                    go(else_ops, fabric, sum, unrated);
                    continue;
                }
                OpKind::Discard { .. } => continue,
                OpKind::Gate { gate, .. } => gate.capability(),
                OpKind::Measure { .. } => MEASURE,
                OpKind::Reset { .. } => RESET,
                OpKind::Configure { .. } => CONFIGURE,
            };
            match fabric.error(cap) {
                Some(e) => *sum += -(1.0 - e).ln(),
                None if !unrated.iter().any(|u| u == cap) => unrated.push(cap.to_owned()),
                None => {}
            }
        }
    }
    let (mut sum, mut unrated) = (0.0, Vec::new());
    go(&c.ops, fabric, &mut sum, &mut unrated);
    unrated.sort_unstable();
    (unrated.is_empty().then_some(sum), unrated)
}

fn schedule_consistency(plan: &Plan, fabric: &Fabric) -> Result<String, String> {
    let s = &plan.schedule;
    let unconditional: Vec<_> = s.slots.iter().filter(|x| !x.conditional).collect();
    for (i, a) in unconditional.iter().enumerate() {
        if a.end < a.start || a.end > s.makespan {
            return Err(format!("slot `{}` lies outside the makespan", a.label));
        }
        for b in &unconditional[i + 1..] {
            let shared = a.sites.iter().any(|q| b.sites.contains(q));
            if shared && a.start < b.end && b.start < a.end {
                return Err(format!("`{}` and `{}` overlap on a site", a.label, b.label));
            }
        }
    }
    if !s.unit {
        for slot in &unconditional {
            let base = slot.label.split(['(', ' ']).next().unwrap_or_default();
            let cap = match base {
                "measure" => Some(MEASURE),
                "reset" => Some(RESET),
                "configure" => Some(CONFIGURE),
                g => GateKind::from_name(g).map(GateKind::capability),
            };
            if let Some(d) = cap.and_then(|c| fabric.duration(c)) {
                if slot.end - slot.start != d {
                    return Err(format!(
                        "`{}` lasts {} ps, the fabric says {d} ps",
                        slot.label,
                        slot.end - slot.start
                    ));
                }
            }
        }
    }
    Ok(format!(
        "{} slots, no site overlaps{}",
        s.slots.len(),
        if s.unit {
            " (unit durations)"
        } else {
            ", durations match the fabric"
        }
    ))
}
