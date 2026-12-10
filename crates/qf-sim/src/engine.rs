//! Execution engine: runs an elaborated [`Circuit`].
//!
//! ## Method
//!
//! 1. **Exact branch enumeration.** The circuit is executed once per *branch*
//!    of measurement outcomes (resets and readout flips also branch). Branches
//!    with zero probability are pruned. This yields the exact outcome
//!    distribution of dynamic circuits (mid-circuit measurement and feedback)
//!    and the exact output channel for returned qubits.
//! 2. **Sampling.** Shots are drawn from the exact distribution with a seeded
//!    ChaCha8 generator — statistically identical to per-shot trajectories, but
//!    `O(shots · log k)` instead of `O(shots · gates · 2ⁿ)`.
//! 3. **Trajectories (fallback).** If enumeration would exceed the branch or
//!    memory budget, each shot is simulated independently.
//!
//! Memory is checked *before* allocation against [`Budget::max_bytes`].

use std::collections::BTreeMap;

use num_complex::Complex64 as C64;
use qf_ir::{Circuit, GateKind, Op, OpKind, Output, SrcSpan};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::analysis::{self, QubitReport};
use crate::density::DensityMatrix;
use crate::linalg::DenseMatrix;
use crate::noise::{self, NoiseModel};
use crate::state::StateVector;

/// Errors raised by simulation.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum SimError {
    #[error("`{gate}` expects {expected} qubit operand(s), found {found}")]
    Arity {
        gate: GateKind,
        expected: usize,
        found: usize,
    },
    #[error("`{gate}` expects {expected} parameter(s), found {found}")]
    Params {
        gate: GateKind,
        expected: usize,
        found: usize,
    },
    #[error("qubit {qubit} is out of range for a {n}-qubit register")]
    QubitOutOfRange { qubit: u32, n: usize },
    #[error("`{gate}` uses qubit {qubit} more than once (aliasing, E1002)")]
    AliasedOperands { gate: GateKind, qubit: u32 },
    #[error("qubit `{0}` is used after discard")]
    UseOfDiscarded(String),
    #[error("classical bit {0} does not exist")]
    UnknownBit(u32),
    #[error("invalid state: {0}")]
    InvalidState(String),
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("{backend:?} for {qubits} qubits needs {required} bytes; budget is {limit} bytes")]
    BudgetExceeded {
        backend: BackendKind,
        qubits: usize,
        required: u128,
        limit: u64,
    },
    #[error("exact enumeration exceeds {limit} branches")]
    TooManyBranches { limit: usize },
    #[error("internal invariant violated: {0}")]
    Internal(&'static str),
}

/// Requested state representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    /// Statevector for ideal runs, density matrix when noise is present.
    #[default]
    Auto,
    StateVector,
    DensityMatrix,
}

/// Resource limits (manuscript §13: limit qubits, RAM, shots and expansion).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    /// Maximum bytes for simultaneously live quantum states.
    pub max_bytes: u64,
    pub max_shots: u64,
    pub max_branches: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Budget {
            max_bytes: 2 << 30,
            max_shots: 10_000_000,
            max_branches: 1 << 16,
        }
    }
}

/// Configuration of one run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunConfig {
    pub shots: u64,
    pub seed: u64,
    #[serde(default)]
    pub backend: BackendKind,
    #[serde(default)]
    pub noise: NoiseModel,
    #[serde(default)]
    pub budget: Budget,
    /// Record per-operation snapshots of one seeded trajectory (Studio inspector).
    #[serde(default)]
    pub record_steps: bool,
    /// Optional amplitudes for the `in` qubits (little-endian over input order).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_amplitudes: Option<Vec<[f64; 2]>>,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig {
            shots: 1024,
            seed: 0x51F_AB1C,
            backend: BackendKind::Auto,
            noise: NoiseModel::ideal(),
            budget: Budget::default(),
            record_steps: false,
            input_amplitudes: None,
        }
    }
}

/// How the counts were produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    ExactThenSample,
    Trajectories,
}

/// Exact probability of each classical outcome string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExactDistribution {
    pub outcomes: Vec<(String, f64)>,
    pub branches: usize,
}

/// Exact output channel restricted to the returned qubits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputState {
    pub qubits: Vec<String>,
    pub rho: DenseMatrix,
    pub reports: Vec<QubitReport>,
}

/// One step of the inspected trajectory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub step: usize,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<SrcSpan>,
    /// Classical bits so far: `-1` unset, `0`, `1`.
    pub bits: Vec<i8>,
    pub alive: Vec<bool>,
    pub qubits: Vec<QubitReport>,
    /// Pairwise concurrence (upper triangle meaningful), present when `n ≤ 10`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub concurrence: Option<Vec<Vec<f64>>>,
    /// Basis-state probabilities, present when `n ≤ 10`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probabilities: Option<Vec<f64>>,
    /// Amplitudes `[re, im]`, present for pure states with `n ≤ 8`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amplitudes: Option<Vec<[f64; 2]>>,
}

/// Result of [`Engine::run`]. Schema `qf.run.v1`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunResult {
    pub schema: &'static str,
    pub backend: BackendKind,
    pub method: Method,
    pub shots: u64,
    pub seed: u64,
    /// Names of the bits forming each outcome key, left to right.
    pub key_bits: Vec<String>,
    pub counts: BTreeMap<String, u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<ExactDistribution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_state: Option<OutputState>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Snapshot>,
    pub notes: Vec<String>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Internal state
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
enum Repr {
    Pure(StateVector),
    Mixed(DensityMatrix),
}

impl Repr {
    fn apply_gate(&mut self, g: GateKind, p: &[f64], q: &[u32]) -> Result<(), SimError> {
        match self {
            Repr::Pure(s) => s.apply_gate(g, p, q),
            Repr::Mixed(d) => d.apply_gate(g, p, q),
        }
    }
    fn prob_one(&self, q: usize) -> f64 {
        match self {
            Repr::Pure(s) => s.prob_one(q),
            Repr::Mixed(d) => d.prob_one(q),
        }
    }
    fn project(&mut self, q: usize, b: u8) -> f64 {
        match self {
            Repr::Pure(s) => s.project(q, b),
            Repr::Mixed(d) => d.project(q, b),
        }
    }
    fn reduced(&self, qs: &[usize]) -> DenseMatrix {
        match self {
            Repr::Pure(s) => s.reduced(qs),
            Repr::Mixed(d) => d.reduced(qs),
        }
    }
    fn probabilities(&self) -> Vec<f64> {
        match self {
            Repr::Pure(s) => s.probabilities(),
            Repr::Mixed(d) => d.probabilities(),
        }
    }
}

#[derive(Debug, Clone)]
struct Branch {
    prob: f64,
    repr: Repr,
    bits: Vec<i8>,
    alive: Vec<bool>,
}

/// Where measurement outcomes come from.
enum Chooser<'a> {
    Enumerate,
    Sample(&'a mut ChaCha8Rng),
}

const PRUNE: f64 = 1e-15;

struct Exec<'c> {
    circuit: &'c Circuit,
    noise: &'c NoiseModel,
    max_branches: usize,
}

impl Exec<'_> {
    fn qname(&self, q: u32) -> String {
        self.circuit
            .qubits
            .get(q as usize)
            .map_or_else(|| format!("q{q}"), |i| i.name.clone())
    }

    fn check_alive(&self, b: &Branch, qs: &[u32]) -> Result<(), SimError> {
        for q in qs {
            match b.alive.get(*q as usize) {
                Some(true) => {}
                Some(false) => return Err(SimError::UseOfDiscarded(self.qname(*q))),
                None => {
                    return Err(SimError::QubitOutOfRange {
                        qubit: *q,
                        n: b.alive.len(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Split (or sample) a branch on the Z outcome of qubit `q`.
    fn branch_on(&self, b: Branch, q: usize, chooser: &mut Chooser<'_>) -> Vec<(u8, Branch)> {
        match chooser {
            Chooser::Enumerate => {
                let p1 = b.repr.prob_one(q);
                let mut out = Vec::with_capacity(2);
                for (outcome, p) in [(0u8, 1.0 - p1), (1u8, p1)] {
                    if p * b.prob <= PRUNE {
                        continue;
                    }
                    let mut nb = b.clone();
                    nb.repr.project(q, outcome);
                    nb.prob *= p;
                    out.push((outcome, nb));
                }
                out
            }
            Chooser::Sample(rng) => {
                let p1 = b.repr.prob_one(q);
                let outcome = u8::from(rng.random::<f64>() < p1);
                let mut nb = b;
                nb.repr.project(q, outcome);
                vec![(outcome, nb)]
            }
        }
    }

    fn run_ops(
        &self,
        ops: &[Op],
        mut branches: Vec<Branch>,
        chooser: &mut Chooser<'_>,
        steps: &mut Option<&mut Vec<Snapshot>>,
    ) -> Result<Vec<Branch>, SimError> {
        for op in ops {
            let mut next = Vec::with_capacity(branches.len());
            for b in branches {
                next.extend(self.run_op(op, b, chooser, steps)?);
                if next.len() > self.max_branches {
                    return Err(SimError::TooManyBranches {
                        limit: self.max_branches,
                    });
                }
            }
            branches = next;
            if let Some(rec) = steps.as_deref_mut() {
                if !matches!(op.kind, OpKind::If { .. }) {
                    if let Some(b) = branches.first() {
                        let step = rec.len();
                        rec.push(snapshot(step, op_label(self.circuit, op), op.span, b));
                    }
                }
            }
        }
        Ok(branches)
    }

    fn run_op(
        &self,
        op: &Op,
        mut b: Branch,
        chooser: &mut Chooser<'_>,
        steps: &mut Option<&mut Vec<Snapshot>>,
    ) -> Result<Vec<Branch>, SimError> {
        match &op.kind {
            OpKind::Gate {
                gate,
                params,
                qubits,
            } => {
                self.check_alive(&b, qubits)?;
                b.repr.apply_gate(*gate, params, qubits)?;
                let p = self.noise.error_for(*gate);
                if p > 0.0 {
                    if let Repr::Mixed(d) = &mut b.repr {
                        if qubits.len() == 1 {
                            d.apply_kraus_1q(qubits[0] as usize, &noise::depolarizing_1q(p));
                        } else {
                            d.depolarize_2q(qubits[0] as usize, qubits[1] as usize, p);
                        }
                    }
                }
                Ok(vec![b])
            }
            OpKind::Measure { qubit, bit } => {
                self.check_alive(&b, &[*qubit])?;
                if *bit as usize >= b.bits.len() {
                    return Err(SimError::UnknownBit(*bit));
                }
                let e = self.noise.measure_error;
                let mut out = Vec::new();
                for (outcome, nb) in self.branch_on(b, *qubit as usize, chooser) {
                    if e > 0.0 {
                        match chooser {
                            Chooser::Enumerate => {
                                for (flip, w) in [(0u8, 1.0 - e), (1u8, e)] {
                                    let mut fb = nb.clone();
                                    fb.prob *= w;
                                    if fb.prob <= PRUNE {
                                        continue;
                                    }
                                    fb.bits[*bit as usize] = (outcome ^ flip) as i8;
                                    out.push(fb);
                                }
                            }
                            Chooser::Sample(rng) => {
                                let flip = u8::from(rng.random::<f64>() < e);
                                let mut fb = nb;
                                fb.bits[*bit as usize] = (outcome ^ flip) as i8;
                                out.push(fb);
                            }
                        }
                    } else {
                        let mut fb = nb;
                        fb.bits[*bit as usize] = outcome as i8;
                        out.push(fb);
                    }
                }
                Ok(out)
            }
            OpKind::Reset { qubit } => {
                self.check_alive(&b, &[*qubit])?;
                let q = *qubit as usize;
                if let Repr::Mixed(d) = &mut b.repr {
                    d.reset(q);
                    return Ok(vec![b]);
                }
                // Pure representation: reset = unrecorded measurement + conditional X.
                let mut out = Vec::new();
                for (outcome, mut nb) in self.branch_on(b, q, chooser) {
                    if outcome == 1 {
                        nb.repr.apply_gate(GateKind::X, &[], &[*qubit])?;
                    }
                    out.push(nb);
                }
                Ok(out)
            }
            OpKind::Discard { qubit } => {
                self.check_alive(&b, &[*qubit])?;
                // Partial trace is deferred: no later operation can touch the
                // qubit, so the statistics of the others are unchanged.
                b.alive[*qubit as usize] = false;
                Ok(vec![b])
            }
            OpKind::Configure { .. } => Ok(vec![b]),
            OpKind::If {
                cond,
                then_ops,
                else_ops,
            } => {
                let mut read = Vec::new();
                cond.bits_read(&mut read);
                if let Some(bad) = read.iter().find(|x| **x as usize >= b.bits.len()) {
                    return Err(SimError::UnknownBit(*bad));
                }
                if read.iter().any(|x| b.bits[*x as usize] < 0) {
                    return Err(SimError::InvalidState(
                        "condition reads a bit that has not been measured".into(),
                    ));
                }
                let bits: Vec<u8> = b.bits.iter().map(|x| (*x).max(0) as u8).collect();
                let body = if cond.truthy(&bits) {
                    then_ops
                } else {
                    else_ops
                };
                self.run_ops(body, vec![b], chooser, steps)
            }
        }
    }
}

fn op_label(c: &Circuit, op: &Op) -> String {
    let q = |i: &u32| {
        c.qubits
            .get(*i as usize)
            .map_or_else(|| format!("q{i}"), |x| x.name.clone())
    };
    match &op.kind {
        OpKind::Gate {
            gate,
            params,
            qubits,
        } => {
            let ps = if params.is_empty() {
                String::new()
            } else {
                format!(
                    "({})",
                    params
                        .iter()
                        .map(|p| format!("{p:.4}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            };
            format!(
                "{gate}{ps} {}",
                qubits.iter().map(q).collect::<Vec<_>>().join(", ")
            )
        }
        OpKind::Measure { qubit, bit } => format!(
            "{} = measure {}",
            c.bits.get(*bit as usize).cloned().unwrap_or_default(),
            q(qubit)
        ),
        OpKind::Reset { qubit } => format!("reset {}", q(qubit)),
        OpKind::Discard { qubit } => format!("discard {}", q(qubit)),
        OpKind::Configure { a, b, on } => {
            format!("configure {a} <-> {b} {}", if *on { "on" } else { "off" })
        }
        OpKind::If { cond, .. } => format!("if {}", cond.render(&c.bits)),
    }
}

fn snapshot(step: usize, label: String, span: Option<SrcSpan>, b: &Branch) -> Snapshot {
    let n = b.alive.len();
    let qubits: Vec<QubitReport> = (0..n)
        .map(|i| analysis::qubit_report(&b.repr.reduced(&[i])))
        .collect();
    let concurrence = (2..=10).contains(&n).then(|| {
        let mut m = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in (i + 1)..n {
                let cval = analysis::concurrence(&b.repr.reduced(&[i, j]));
                m[i][j] = cval;
                m[j][i] = cval;
            }
        }
        m
    });
    let probabilities = (n <= 10).then(|| b.repr.probabilities());
    let amplitudes = match &b.repr {
        Repr::Pure(s) if n <= 8 => Some(s.amplitudes().iter().map(|a| [a.re, a.im]).collect()),
        _ => None,
    };
    Snapshot {
        step,
        label,
        span,
        bits: b.bits.clone(),
        alive: b.alive.clone(),
        qubits,
        concurrence,
        probabilities,
        amplitudes,
    }
}

/// The simulation engine.
pub struct Engine;

impl Engine {
    /// Run a circuit according to `cfg`.
    pub fn run(circuit: &Circuit, cfg: &RunConfig) -> Result<RunResult, SimError> {
        cfg.noise.validate()?;
        if cfg.shots > cfg.budget.max_shots {
            return Err(SimError::InvalidConfig(format!(
                "{} shots exceed the budget of {}",
                cfg.shots, cfg.budget.max_shots
            )));
        }
        let n = circuit.num_qubits();
        let mut notes = Vec::new();
        let backend = match cfg.backend {
            BackendKind::Auto if cfg.noise.is_ideal() => BackendKind::StateVector,
            BackendKind::Auto => BackendKind::DensityMatrix,
            other => other,
        };
        if backend == BackendKind::StateVector && !cfg.noise.is_ideal() {
            return Err(SimError::InvalidConfig(
                "noise models require the density-matrix backend".into(),
            ));
        }
        let state_bytes = match backend {
            BackendKind::DensityMatrix => crate::density_bytes(n),
            _ => crate::statevector_bytes(n),
        }
        .unwrap_or(u128::MAX);
        if state_bytes > u128::from(cfg.budget.max_bytes) {
            return Err(SimError::BudgetExceeded {
                backend,
                qubits: n,
                required: state_bytes,
                limit: cfg.budget.max_bytes,
            });
        }
        if cfg.noise.is_ideal() {
            notes.push("ideal model: no noise, no timing".to_string());
        } else {
            notes.push(
                "noise: depolarizing after gates and readout flips (density matrix)".to_string(),
            );
        }

        let initial = initial_branch(circuit, backend, cfg.input_amplitudes.as_deref())?;
        let mem_branches = (u128::from(cfg.budget.max_bytes) / state_bytes.max(1)) as usize;
        let exec = Exec {
            circuit,
            noise: &cfg.noise,
            max_branches: cfg.budget.max_branches.min(mem_branches.max(1)),
        };

        let key_bits: Vec<u32> = match &circuit.output {
            Output::Bits(b) => b.clone(),
            _ => (0..circuit.num_bits() as u32).collect(),
        };
        let key_names = key_bits
            .iter()
            .map(|b| circuit.bits.get(*b as usize).cloned().unwrap_or_default())
            .collect();
        let key_of = |bits: &[i8]| -> String {
            key_bits
                .iter()
                .map(|b| match bits[*b as usize] {
                    0 => '0',
                    1 => '1',
                    _ => '-',
                })
                .collect()
        };

        let mut rng = ChaCha8Rng::seed_from_u64(cfg.seed);
        let mut steps = Vec::new();
        if cfg.record_steps {
            let mut trng = ChaCha8Rng::seed_from_u64(cfg.seed ^ 0x9E37_79B9_7F4A_7C15);
            steps.push(snapshot(0, "initial state".into(), None, &initial));
            let mut rec: Option<&mut Vec<Snapshot>> = Some(&mut steps);
            exec.run_ops(
                &circuit.ops,
                vec![initial.clone()],
                &mut Chooser::Sample(&mut trng),
                &mut rec,
            )?;
            notes.push("steps follow one seeded trajectory".to_string());
        }

        match exec.run_ops(
            &circuit.ops,
            vec![initial.clone()],
            &mut Chooser::Enumerate,
            &mut None,
        ) {
            Ok(branches) => {
                let mut dist: BTreeMap<String, f64> = BTreeMap::new();
                for b in &branches {
                    *dist.entry(key_of(&b.bits)).or_default() += b.prob;
                }
                let outcomes: Vec<(String, f64)> = dist.into_iter().collect();
                let counts = sample_counts(&outcomes, cfg.shots, &mut rng);
                let output_state = output_state(circuit, &branches);
                Ok(RunResult {
                    schema: "qf.run.v1",
                    backend,
                    method: Method::ExactThenSample,
                    shots: cfg.shots,
                    seed: cfg.seed,
                    key_bits: key_names,
                    counts,
                    exact: Some(ExactDistribution {
                        outcomes,
                        branches: branches.len(),
                    }),
                    output_state,
                    steps,
                    notes,
                })
            }
            Err(SimError::TooManyBranches { limit }) => {
                notes.push(format!(
                    "exact enumeration exceeded {limit} branches; used per-shot trajectories"
                ));
                let mut counts: BTreeMap<String, u64> = BTreeMap::new();
                for _ in 0..cfg.shots {
                    let out = exec.run_ops(
                        &circuit.ops,
                        vec![initial.clone()],
                        &mut Chooser::Sample(&mut rng),
                        &mut None,
                    )?;
                    let b = out.first().ok_or(SimError::Internal("empty trajectory"))?;
                    *counts.entry(key_of(&b.bits)).or_default() += 1;
                }
                Ok(RunResult {
                    schema: "qf.run.v1",
                    backend,
                    method: Method::Trajectories,
                    shots: cfg.shots,
                    seed: cfg.seed,
                    key_bits: key_names,
                    counts,
                    exact: None,
                    output_state: None,
                    steps,
                    notes,
                })
            }
            Err(e) => Err(e),
        }
    }
}

fn initial_branch(
    c: &Circuit,
    backend: BackendKind,
    input: Option<&[[f64; 2]]>,
) -> Result<Branch, SimError> {
    let n = c.num_qubits();
    let inputs: Vec<usize> = (0..n).filter(|i| c.qubits[*i].input).collect();
    let sv = match input {
        None => StateVector::zero(n),
        Some(amps) => {
            if amps.len() != 1usize << inputs.len() {
                return Err(SimError::InvalidConfig(format!(
                    "input_amplitudes has {} entries; {} input qubit(s) need {}",
                    amps.len(),
                    inputs.len(),
                    1usize << inputs.len()
                )));
            }
            let mut full = vec![C64::new(0.0, 0.0); 1usize << n];
            for (i, a) in amps.iter().enumerate() {
                let idx: usize = inputs
                    .iter()
                    .enumerate()
                    .filter(|(b, _)| i >> b & 1 == 1)
                    .map(|(_, q)| 1usize << q)
                    .sum();
                full[idx] = C64::new(a[0], a[1]);
            }
            StateVector::from_amplitudes(full)?
        }
    };
    let repr = match backend {
        BackendKind::DensityMatrix => Repr::Mixed(DensityMatrix::from_pure(&sv)),
        _ => Repr::Pure(sv),
    };
    Ok(Branch {
        prob: 1.0,
        repr,
        bits: vec![-1; c.num_bits()],
        alive: vec![true; n],
    })
}

fn sample_counts(
    outcomes: &[(String, f64)],
    shots: u64,
    rng: &mut ChaCha8Rng,
) -> BTreeMap<String, u64> {
    let mut cdf = Vec::with_capacity(outcomes.len());
    let mut acc = 0.0;
    for (_, p) in outcomes {
        acc += p;
        cdf.push(acc);
    }
    let total = acc;
    let mut counts = BTreeMap::new();
    for _ in 0..shots {
        let u = rng.random::<f64>() * total;
        let i = cdf.partition_point(|c| *c <= u).min(outcomes.len() - 1);
        *counts.entry(outcomes[i].0.clone()).or_insert(0) += 1;
    }
    counts
}

fn output_state(c: &Circuit, branches: &[Branch]) -> Option<OutputState> {
    let Output::Qubits(qs) = &c.output else {
        return None;
    };
    let idx: Vec<usize> = qs.iter().map(|q| *q as usize).collect();
    let mut rho = DenseMatrix::zeros(1usize << idx.len());
    for b in branches {
        let r = b.repr.reduced(&idx);
        for (a, x) in rho.data.iter_mut().zip(&r.data) {
            *a += x * b.prob;
        }
    }
    let reports = (0..idx.len())
        .map(|k| {
            let others: Vec<usize> = (0..idx.len()).filter(|j| *j != k).collect();
            analysis::qubit_report(&partial_trace(&rho, idx.len(), &others))
        })
        .collect();
    Some(OutputState {
        qubits: qs
            .iter()
            .map(|q| {
                c.qubits
                    .get(*q as usize)
                    .map(|x| x.name.clone())
                    .unwrap_or_default()
            })
            .collect(),
        rho,
        reports,
    })
}

/// Trace out the listed local qubits of a `k`-qubit matrix.
fn partial_trace(rho: &DenseMatrix, k: usize, trace_out: &[usize]) -> DenseMatrix {
    let keep: Vec<usize> = (0..k).filter(|q| !trace_out.contains(q)).collect();
    let dim = 1usize << keep.len();
    let mask: usize = keep.iter().map(|q| 1usize << q).sum();
    let dep = |i: usize| -> usize {
        keep.iter()
            .enumerate()
            .filter(|(b, _)| i >> b & 1 == 1)
            .map(|(_, q)| 1usize << q)
            .sum()
    };
    let mut out = DenseMatrix::zeros(dim);
    for env in (0..1usize << k).filter(|x| x & mask == 0) {
        for i in 0..dim {
            for j in 0..dim {
                out.add_at(i, j, rho.get(env | dep(i), env | dep(j)));
            }
        }
    }
    out
}
