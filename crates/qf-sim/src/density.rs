//! Mixed-state backend (density matrix), manuscript §6.1.
//!
//! `ρ` is stored row-major as a flat buffer of length `4^n` where entry
//! `(r, c)` lives at index `(r << n) | c`. Viewed as a vector over `2n`
//! qubits, row bits are positions `n..2n` and column bits `0..n`, so
//! `ρ ↦ U ρ U†` is `U` on the row bits and `conj(U)` on the column bits.
//! This lets every amplitude kernel be reused unchanged.

use num_complex::Complex64 as C64;
use qf_ir::GateKind;

use crate::engine::SimError;
use crate::gates::{self, M2};
use crate::kernels;
use crate::linalg::DenseMatrix;
use crate::state::{StateVector, check_operands};

/// Density matrix of `n` qubits.
#[derive(Debug, Clone, PartialEq)]
pub struct DensityMatrix {
    n: usize,
    data: Vec<C64>,
}

impl DensityMatrix {
    /// `|0…0⟩⟨0…0|`.
    pub fn zero(n: usize) -> Self {
        let mut data = vec![C64::new(0.0, 0.0); 1usize << (2 * n)];
        data[0] = C64::new(1.0, 0.0);
        DensityMatrix { n, data }
    }

    /// `|ψ⟩⟨ψ|`.
    pub fn from_pure(s: &StateVector) -> Self {
        let n = s.num_qubits();
        let a = s.amplitudes();
        let dim = a.len();
        let mut data = vec![C64::new(0.0, 0.0); dim * dim];
        for r in 0..dim {
            if a[r] == C64::new(0.0, 0.0) {
                continue;
            }
            for c in 0..dim {
                data[(r << n) | c] = a[r] * a[c].conj();
            }
        }
        DensityMatrix { n, data }
    }

    pub fn num_qubits(&self) -> usize {
        self.n
    }

    #[inline]
    pub fn entry(&self, r: usize, c: usize) -> C64 {
        self.data[(r << self.n) | c]
    }

    pub fn trace(&self) -> f64 {
        (0..1usize << self.n).map(|i| self.entry(i, i).re).sum()
    }

    /// Diagonal: probability of each computational basis state.
    pub fn probabilities(&self) -> Vec<f64> {
        (0..1usize << self.n)
            .map(|i| self.entry(i, i).re.max(0.0))
            .collect()
    }

    /// `ρ ↦ M ρ M†` for a single-qubit operator `M` (not necessarily unitary).
    pub fn conjugate_1q(&mut self, q: usize, m: &M2) {
        kernels::apply_1q(&mut self.data, q + self.n, m);
        kernels::apply_1q(&mut self.data, q, &gates::conj(m));
    }

    pub fn apply_gate(
        &mut self,
        g: GateKind,
        params: &[f64],
        qubits: &[u32],
    ) -> Result<(), SimError> {
        check_operands(g, params, qubits, self.n)?;
        let n = self.n;
        match g {
            GateKind::Cx => {
                let (c, t) = (qubits[0] as usize, qubits[1] as usize);
                kernels::apply_controlled_1q(&mut self.data, 1 << (c + n), t + n, &gates::X);
                kernels::apply_controlled_1q(&mut self.data, 1 << c, t, &gates::X);
            }
            GateKind::Cz => {
                let (a, b) = (qubits[0] as usize, qubits[1] as usize);
                let row = (1usize << (a + n)) | (1usize << (b + n));
                let col = (1usize << a) | (1usize << b);
                kernels::apply_phase(&mut self.data, |i| {
                    let sign = (i & row == row) ^ (i & col == col);
                    C64::new(if sign { -1.0 } else { 1.0 }, 0.0)
                });
            }
            GateKind::Swap => {
                let (a, b) = (qubits[0] as usize, qubits[1] as usize);
                kernels::apply_swap(&mut self.data, a + n, b + n);
                kernels::apply_swap(&mut self.data, a, b);
            }
            _ => {
                let m = gates::matrix_1q(g, params).ok_or(SimError::Internal("1q matrix"))?;
                self.conjugate_1q(qubits[0] as usize, &m);
            }
        }
        Ok(())
    }

    /// Probability of reading 1 on qubit `q`: `Tr(P₁ ρ)`.
    pub fn prob_one(&self, q: usize) -> f64 {
        (0..1usize << self.n)
            .filter(|r| r >> q & 1 == 1)
            .map(|r| self.entry(r, r).re)
            .sum::<f64>()
            .clamp(0.0, 1.0)
    }

    /// `ρ ↦ P_b ρ P_b / p_b`. Returns `p_b`; leaves `ρ` unnormalized if `p_b = 0`.
    pub fn project(&mut self, q: usize, outcome: u8) -> f64 {
        let p1 = self.prob_one(q);
        let p = if outcome == 1 { p1 } else { 1.0 - p1 };
        let n = self.n;
        let want = u8::from(outcome == 1);
        let k = if p > 0.0 { 1.0 / p } else { 0.0 };
        kernels::apply_phase(&mut self.data, |i| {
            let r_ok = ((i >> (q + n)) & 1) as u8 == want;
            let c_ok = ((i >> q) & 1) as u8 == want;
            C64::new(if r_ok && c_ok { k } else { 0.0 }, 0.0)
        });
        p
    }

    /// Local reset (manuscript §6.1): `ρ' = |0⟩⟨0|_q ⊗ Tr_q(ρ)`.
    pub fn reset(&mut self, q: usize) {
        let n = self.n;
        let dim = 1usize << n;
        let b = 1usize << q;
        let mut out = vec![C64::new(0.0, 0.0); self.data.len()];
        for r in (0..dim).filter(|r| r & b == 0) {
            for c in (0..dim).filter(|c| c & b == 0) {
                out[(r << n) | c] = self.entry(r, c) + self.entry(r | b, c | b);
            }
        }
        self.data = out;
    }

    /// Apply a single-qubit CPTP channel given by Kraus operators.
    pub fn apply_kraus_1q(&mut self, q: usize, kraus: &[M2]) {
        let mut acc = vec![C64::new(0.0, 0.0); self.data.len()];
        for k in kraus {
            let mut t = self.clone();
            t.conjugate_1q(q, k);
            for (a, b) in acc.iter_mut().zip(&t.data) {
                *a += b;
            }
        }
        self.data = acc;
    }

    /// Two-qubit depolarizing channel with total error probability `p`.
    pub fn depolarize_2q(&mut self, a: usize, b: usize, p: f64) {
        let paulis = [gates::I2, gates::X, gates::Y, gates::Z];
        let mut acc: Vec<C64> = self.data.iter().map(|x| x * (1.0 - p)).collect();
        let w = p / 15.0;
        for (i, pa) in paulis.iter().enumerate() {
            for (j, pb) in paulis.iter().enumerate() {
                if i == 0 && j == 0 {
                    continue;
                }
                let mut t = self.clone();
                t.conjugate_1q(a, pa);
                t.conjugate_1q(b, pb);
                for (x, y) in acc.iter_mut().zip(&t.data) {
                    *x += y * w;
                }
            }
        }
        self.data = acc;
    }

    /// Reduced density matrix over `qubits` (`qubits[0]` is the LSB).
    pub fn reduced(&self, qubits: &[usize]) -> DenseMatrix {
        let dim_full = 1usize << self.n;
        let k = qubits.len();
        let dim = 1usize << k;
        let mask: usize = qubits.iter().map(|q| 1usize << q).sum();
        let offsets: Vec<usize> = (0..dim)
            .map(|i| {
                qubits
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| i >> bit & 1 == 1)
                    .map(|(_, q)| 1usize << q)
                    .sum()
            })
            .collect();
        let mut rho = DenseMatrix::zeros(dim);
        for env in (0..dim_full).filter(|x| x & mask == 0) {
            for (i, oi) in offsets.iter().enumerate() {
                for (j, oj) in offsets.iter().enumerate() {
                    rho.add_at(i, j, self.entry(env | oi, env | oj));
                }
            }
        }
        rho
    }

    /// Purity `Tr(ρ²)`.
    pub fn purity(&self) -> f64 {
        self.data.iter().map(C64::norm_sqr).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bell() -> DensityMatrix {
        let mut d = DensityMatrix::zero(2);
        d.apply_gate(GateKind::H, &[], &[0]).unwrap();
        d.apply_gate(GateKind::Cx, &[], &[0, 1]).unwrap();
        d
    }

    #[test]
    fn matches_pure_evolution() {
        let mut s = StateVector::zero(3);
        let mut d = DensityMatrix::zero(3);
        let prog: [(GateKind, &[f64], &[u32]); 5] = [
            (GateKind::H, &[], &[0]),
            (GateKind::Ry, &[0.37], &[2]),
            (GateKind::Cx, &[], &[0, 1]),
            (GateKind::Cz, &[], &[1, 2]),
            (GateKind::Swap, &[], &[0, 2]),
        ];
        for (g, p, q) in prog {
            s.apply_gate(g, p, q).unwrap();
            d.apply_gate(g, p, q).unwrap();
        }
        let expect = DensityMatrix::from_pure(&s);
        let diff = d
            .data
            .iter()
            .zip(&expect.data)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, f64::max);
        assert!(diff < 1e-12, "diff {diff}");
    }

    /// Manuscript §14.1: "Reset em Bell — um qubit em zero, outro em I/2".
    #[test]
    fn reset_in_bell_gives_zero_and_maximally_mixed() {
        let mut d = bell();
        d.reset(0);
        assert!((d.trace() - 1.0).abs() < 1e-12);
        let q0 = d.reduced(&[0]);
        assert!((q0.get(0, 0).re - 1.0).abs() < 1e-12);
        let q1 = d.reduced(&[1]);
        assert!((q1.get(0, 0).re - 0.5).abs() < 1e-12);
        assert!((q1.get(1, 1).re - 0.5).abs() < 1e-12);
        assert!(q1.get(0, 1).norm() < 1e-12);
    }

    /// Manuscript §8.1: a Z-basis histogram cannot distinguish Bell from the
    /// classical mixture of |00⟩ and |11⟩, but X-basis correlations can.
    #[test]
    fn bell_vs_classical_mixture() {
        let bell = bell();
        let mut mix = bell.clone();
        // Fully dephase qubit 0: kills the |00⟩⟨11| coherence.
        mix.apply_kraus_1q(
            0,
            &[
                gates::scale(&gates::I2, 0.5f64.sqrt()),
                gates::scale(&gates::Z, 0.5f64.sqrt()),
            ],
        );
        assert_eq!(
            bell.probabilities()
                .iter()
                .map(|p| (p * 1e9).round())
                .collect::<Vec<_>>(),
            mix.probabilities()
                .iter()
                .map(|p| (p * 1e9).round())
                .collect::<Vec<_>>()
        );
        let xx = |mut d: DensityMatrix| {
            d.apply_gate(GateKind::H, &[], &[0]).unwrap();
            d.apply_gate(GateKind::H, &[], &[1]).unwrap();
            let p = d.probabilities();
            p[0] + p[3] - p[1] - p[2]
        };
        assert!((xx(bell) - 1.0).abs() < 1e-12);
        assert!(xx(mix).abs() < 1e-12);
    }
}
