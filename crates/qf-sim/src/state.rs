//! Pure-state backend (statevector).

use num_complex::Complex64 as C64;
use qf_ir::GateKind;

use crate::engine::SimError;
use crate::gates::{self, M2};
use crate::kernels;
use crate::linalg::DenseMatrix;

/// Normalized pure state of `n` qubits. Index bit `k` is qubit `k`.
#[derive(Debug, Clone, PartialEq)]
pub struct StateVector {
    n: usize,
    amps: Vec<C64>,
}

/// Validate gate operands: arity, range and distinctness (no aliasing).
pub(crate) fn check_operands(
    g: GateKind,
    params: &[f64],
    qubits: &[u32],
    n: usize,
) -> Result<(), SimError> {
    if qubits.len() != g.arity() {
        return Err(SimError::Arity {
            gate: g,
            expected: g.arity(),
            found: qubits.len(),
        });
    }
    if params.len() != g.num_params() {
        return Err(SimError::Params {
            gate: g,
            expected: g.num_params(),
            found: params.len(),
        });
    }
    for (i, q) in qubits.iter().enumerate() {
        if *q as usize >= n {
            return Err(SimError::QubitOutOfRange { qubit: *q, n });
        }
        if qubits[..i].contains(q) {
            return Err(SimError::AliasedOperands { gate: g, qubit: *q });
        }
    }
    Ok(())
}

impl StateVector {
    /// `|0…0⟩` on `n` qubits.
    pub fn zero(n: usize) -> Self {
        let mut amps = vec![C64::new(0.0, 0.0); 1usize << n];
        amps[0] = C64::new(1.0, 0.0);
        StateVector { n, amps }
    }

    /// Build from amplitudes (length must be a power of two; normalized to 1 within 1e-9).
    pub fn from_amplitudes(amps: Vec<C64>) -> Result<Self, SimError> {
        let len = amps.len();
        if !len.is_power_of_two() {
            return Err(SimError::InvalidState(format!(
                "length {len} is not a power of two"
            )));
        }
        let norm = kernels::norm_sqr(&amps);
        if (norm - 1.0).abs() > 1e-9 {
            return Err(SimError::InvalidState(format!(
                "state norm² is {norm}, expected 1"
            )));
        }
        Ok(StateVector {
            n: len.trailing_zeros() as usize,
            amps,
        })
    }

    pub fn num_qubits(&self) -> usize {
        self.n
    }

    pub fn amplitudes(&self) -> &[C64] {
        &self.amps
    }

    /// Apply a 2×2 matrix to qubit `q`.
    pub fn apply_matrix(&mut self, q: usize, m: &M2) {
        kernels::apply_1q(&mut self.amps, q, m);
    }

    /// Apply a named gate after validating operands.
    pub fn apply_gate(
        &mut self,
        g: GateKind,
        params: &[f64],
        qubits: &[u32],
    ) -> Result<(), SimError> {
        check_operands(g, params, qubits, self.n)?;
        match g {
            GateKind::Cx => {
                let (c, t) = (qubits[0] as usize, qubits[1] as usize);
                kernels::apply_controlled_1q(&mut self.amps, 1 << c, t, &gates::X);
            }
            GateKind::Cz => {
                let mask = (1usize << qubits[0]) | (1usize << qubits[1]);
                kernels::apply_phase(&mut self.amps, |i| {
                    if i & mask == mask {
                        C64::new(-1.0, 0.0)
                    } else {
                        C64::new(1.0, 0.0)
                    }
                });
            }
            GateKind::Swap => {
                kernels::apply_swap(&mut self.amps, qubits[0] as usize, qubits[1] as usize)
            }
            _ => {
                let m = gates::matrix_1q(g, params).ok_or(SimError::Internal("1q matrix"))?;
                kernels::apply_1q(&mut self.amps, qubits[0] as usize, &m);
            }
        }
        Ok(())
    }

    /// Probability of reading 1 on qubit `q`.
    pub fn prob_one(&self, q: usize) -> f64 {
        kernels::prob_one(&self.amps, q).clamp(0.0, 1.0)
    }

    /// Project qubit `q` onto `outcome`. Returns the outcome probability; the state
    /// is renormalized when the probability is positive.
    pub fn project(&mut self, q: usize, outcome: u8) -> f64 {
        let p1 = self.prob_one(q);
        let p = if outcome == 1 { p1 } else { 1.0 - p1 };
        if p > 0.0 {
            kernels::collapse(&mut self.amps, q, outcome, p);
        }
        p
    }

    /// Probability of each computational basis state.
    pub fn probabilities(&self) -> Vec<f64> {
        self.amps.iter().map(C64::norm_sqr).collect()
    }

    /// Reduced density matrix over `qubits` (ordered: `qubits[0]` is the LSB).
    pub fn reduced(&self, qubits: &[usize]) -> DenseMatrix {
        let k = qubits.len();
        let dim = 1usize << k;
        let mask: usize = qubits.iter().map(|q| 1usize << q).sum();
        let deposit = |i: usize| -> usize {
            qubits
                .iter()
                .enumerate()
                .filter(|(b, _)| i >> b & 1 == 1)
                .map(|(_, q)| 1usize << q)
                .sum()
        };
        let offsets: Vec<usize> = (0..dim).map(deposit).collect();
        let mut rho = DenseMatrix::zeros(dim);
        let mut v = vec![C64::new(0.0, 0.0); dim];
        for env in (0..self.amps.len()).filter(|x| x & mask == 0) {
            let mut any = false;
            for (i, off) in offsets.iter().enumerate() {
                v[i] = self.amps[env | off];
                any |= v[i] != C64::new(0.0, 0.0);
            }
            if !any {
                continue;
            }
            for i in 0..dim {
                if v[i] == C64::new(0.0, 0.0) {
                    continue;
                }
                for j in 0..dim {
                    rho.add_at(i, j, v[i] * v[j].conj());
                }
            }
        }
        rho
    }

    /// Inner product `⟨self|other⟩`.
    pub fn inner(&self, other: &StateVector) -> C64 {
        self.amps
            .iter()
            .zip(&other.amps)
            .map(|(a, b)| a.conj() * b)
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bell_reduced_state_is_maximally_mixed() {
        let mut s = StateVector::zero(2);
        s.apply_gate(GateKind::H, &[], &[0]).unwrap();
        s.apply_gate(GateKind::Cx, &[], &[0, 1]).unwrap();
        let r = s.reduced(&[0]);
        assert!((r.get(0, 0).re - 0.5).abs() < 1e-12);
        assert!(r.get(0, 1).norm() < 1e-12);
        let full = s.reduced(&[0, 1]);
        assert!((full.trace().re - 1.0).abs() < 1e-12);
    }

    #[test]
    fn aliasing_and_range_are_rejected() {
        let mut s = StateVector::zero(2);
        assert!(matches!(
            s.apply_gate(GateKind::Cx, &[], &[1, 1]),
            Err(SimError::AliasedOperands { .. })
        ));
        assert!(matches!(
            s.apply_gate(GateKind::H, &[], &[5]),
            Err(SimError::QubitOutOfRange { .. })
        ));
    }
}
