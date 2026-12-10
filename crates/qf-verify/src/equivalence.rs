//! Equivalence of quantum instruments by exact branch enumeration on the
//! Choi state.
//!
//! Each input qubit is maximally entangled with a fresh reference qubit; both
//! circuits then run on every measurement branch. Two instruments are equal
//! iff, for every outcome of the logical classical bits, the unnormalized
//! reduced state of (output qubits ⊗ references) is the same. Branches that
//! differ only in bits the logical circuit does not have (scratch bits of an
//! emulated reset, for example) are summed, as they are indistinguishable.

use std::collections::BTreeMap;

use qf_ir::{Circuit, GateKind, Op, OpKind, Output};
use qf_sim::StateVector;
use qf_sim::linalg::DenseMatrix;
use serde::{Deserialize, Serialize};

/// Resource limits of the exact check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Largest register (sites or logical qubits, plus references) simulated.
    pub max_qubits: usize,
    pub max_branches: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_qubits: 20,
            max_branches: 4096,
        }
    }
}

/// Absolute tolerance on branch probabilities and on entries of the
/// conditional Choi states (FP64 arithmetic).
pub(crate) const TOL: f64 = 1e-9;
const PROB_EPS: f64 = 1e-14;

#[derive(Debug)]
pub enum Result {
    Equivalent { branches: usize, refs: usize },
    Different(String),
    TooLarge(String),
}

#[derive(Clone)]
struct Branch {
    weight: f64,
    state: StateVector,
    bits: Vec<u8>,
    set: Vec<bool>,
}

struct Run {
    branches: Vec<Branch>,
    max: usize,
}

impl Run {
    fn ops(&mut self, ops: &[Op]) -> std::result::Result<(), String> {
        for op in ops {
            match &op.kind {
                OpKind::Gate {
                    gate,
                    params,
                    qubits,
                } => {
                    for b in &mut self.branches {
                        b.state
                            .apply_gate(*gate, params, qubits)
                            .map_err(|e| e.to_string())?;
                    }
                }
                OpKind::Measure { qubit, bit } => self.split(*qubit, Some(*bit))?,
                OpKind::Reset { qubit } => self.split(*qubit, None)?,
                OpKind::Discard { .. } | OpKind::Configure { .. } => {}
                OpKind::If {
                    cond,
                    then_ops,
                    else_ops,
                } => {
                    let (taken, other): (Vec<Branch>, Vec<Branch>) =
                        std::mem::take(&mut self.branches)
                            .into_iter()
                            .partition(|b| cond.truthy(&b.bits));
                    self.branches = taken;
                    self.ops(then_ops)?;
                    let mut done = std::mem::replace(&mut self.branches, other);
                    self.ops(else_ops)?;
                    done.append(&mut self.branches);
                    self.branches = done;
                }
            }
        }
        Ok(())
    }

    /// Measure (recording `bit`) or reset (`bit = None`) qubit `q` in every branch.
    fn split(&mut self, q: u32, bit: Option<u32>) -> std::result::Result<(), String> {
        let mut next = Vec::with_capacity(self.branches.len() * 2);
        for b in std::mem::take(&mut self.branches) {
            for outcome in [0u8, 1] {
                let mut c = b.clone();
                let p = c.state.project(q as usize, outcome);
                if p <= PROB_EPS {
                    continue;
                }
                c.weight *= p;
                match bit {
                    Some(k) => {
                        c.bits[k as usize] = outcome;
                        c.set[k as usize] = true;
                    }
                    None if outcome == 1 => c
                        .state
                        .apply_gate(GateKind::X, &[], &[q])
                        .map_err(|e| e.to_string())?,
                    None => {}
                }
                next.push(c);
            }
        }
        if next.len() > self.max {
            return Err(format!("more than {} measurement branches", self.max));
        }
        self.branches = next;
        Ok(())
    }
}

/// Unnormalized conditional states, keyed by the first `nbits` classical bits.
fn instrument(
    c: &Circuit,
    inputs: &[u32],
    kept: &[usize],
    nbits: usize,
    limits: &Limits,
) -> std::result::Result<BTreeMap<String, (f64, DenseMatrix)>, String> {
    let n = c.qubits.len();
    let mut state = StateVector::zero(n + inputs.len());
    for (k, q) in inputs.iter().enumerate() {
        let r = (n + k) as u32;
        state
            .apply_gate(GateKind::H, &[], &[r])
            .map_err(|e| e.to_string())?;
        state
            .apply_gate(GateKind::Cx, &[], &[r, *q])
            .map_err(|e| e.to_string())?;
    }
    let mut run = Run {
        branches: vec![Branch {
            weight: 1.0,
            state,
            bits: vec![0; c.bits.len()],
            set: vec![false; c.bits.len()],
        }],
        max: limits.max_branches,
    };
    run.ops(&c.ops)?;
    let dim = 1usize << kept.len();
    let mut out: BTreeMap<String, (f64, DenseMatrix)> = BTreeMap::new();
    for b in run.branches {
        let key: String = (0..nbits)
            .map(|i| match (b.set[i], b.bits[i]) {
                (false, _) => '-',
                (true, 0) => '0',
                (true, _) => '1',
            })
            .collect();
        let rho = b.state.reduced(kept);
        let entry = out
            .entry(key)
            .or_insert_with(|| (0.0, DenseMatrix::zeros(dim)));
        entry.0 += b.weight;
        for i in 0..dim {
            for j in 0..dim {
                entry.1.add_at(i, j, rho.get(i, j) * b.weight);
            }
        }
    }
    Ok(out)
}

pub fn check(
    logical: &Circuit,
    phys: &Circuit,
    initial: &[u32],
    fin: &[u32],
    limits: &Limits,
) -> Result {
    let inputs: Vec<u32> = (0..logical.qubits.len() as u32)
        .filter(|q| logical.qubits[*q as usize].input)
        .collect();
    let refs = inputs.len();
    let (nl, np) = (logical.qubits.len(), phys.qubits.len());
    let widest = nl.max(np) + refs;
    if widest > limits.max_qubits {
        return Result::TooLarge(format!(
            "exact check needs {widest} qubits (limit {}); use a smaller fabric profile or raise the limit",
            limits.max_qubits
        ));
    }
    let outputs: Vec<u32> = match &logical.output {
        Output::Qubits(qs) => qs.clone(),
        _ => vec![],
    };
    let kept_l: Vec<usize> = outputs
        .iter()
        .map(|q| *q as usize)
        .chain((0..refs).map(|k| nl + k))
        .collect();
    let kept_p: Vec<usize> = outputs
        .iter()
        .map(|q| fin[*q as usize] as usize)
        .chain((0..refs).map(|k| np + k))
        .collect();
    let phys_inputs: Vec<u32> = inputs.iter().map(|q| initial[*q as usize]).collect();
    let nbits = logical.bits.len();

    let l = match instrument(logical, &inputs, &kept_l, nbits, limits) {
        Ok(m) => m,
        Err(e) => return Result::TooLarge(format!("logical circuit: {e}")),
    };
    let p = match instrument(phys, &phys_inputs, &kept_p, nbits, limits) {
        Ok(m) => m,
        Err(e) => return Result::TooLarge(format!("physical plan: {e}")),
    };
    let significant = |m: &BTreeMap<String, (f64, DenseMatrix)>| -> Vec<String> {
        m.iter()
            .filter(|(_, (w, _))| *w > TOL)
            .map(|(k, _)| k.clone())
            .collect()
    };
    let (kl, kp) = (significant(&l), significant(&p));
    if kl != kp {
        return Result::Different(format!(
            "possible outcomes differ: logical {kl:?}, physical {kp:?}"
        ));
    }
    for k in &kl {
        let (wl, rl) = &l[k];
        let (wp, rp) = &p[k];
        if (wl - wp).abs() > TOL {
            return Result::Different(format!(
                "P({k}) is {wl:.12} logically but {wp:.12} physically"
            ));
        }
        let d = rl.max_abs_diff(rp);
        if d > TOL {
            return Result::Different(format!(
                "for outcome {k} the conditional state of outputs and references differs by {d:.3e}"
            ));
        }
    }
    Result::Equivalent {
        branches: kl.len(),
        refs,
    }
}
