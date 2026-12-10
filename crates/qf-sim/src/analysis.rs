//! Entanglement and single-qubit analysis of (reduced) states.
//!
//! Everything here is a *simulator-only observation* (effect `O`, manuscript
//! §6.2): it reads amplitudes that hardware cannot expose.

use num_complex::Complex64 as C64;
use serde::{Deserialize, Serialize};

use crate::linalg::DenseMatrix;

/// Single-qubit summary derived from its reduced density matrix.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QubitReport {
    /// Bloch vector `(⟨X⟩, ⟨Y⟩, ⟨Z⟩)`; its length is 1 iff the qubit is pure.
    pub bloch: [f64; 3],
    /// `Tr(ρ²)` in `[1/2, 1]`.
    pub purity: f64,
    /// Von Neumann entropy in bits; for a globally pure state this is the
    /// entanglement entropy between the qubit and the rest.
    pub entropy: f64,
    /// Probability of reading 1.
    pub p1: f64,
}

/// Bloch vector of a 2×2 density matrix: `ρ = (I + xX + yY + zZ)/2`.
pub fn bloch(rho: &DenseMatrix) -> [f64; 3] {
    let r01 = rho.get(0, 1);
    [
        2.0 * r01.re,
        -2.0 * r01.im,
        rho.get(0, 0).re - rho.get(1, 1).re,
    ]
}

fn binary_entropy(p: f64) -> f64 {
    let h = |x: f64| if x <= 1e-15 { 0.0 } else { -x * x.log2() };
    h(p) + h(1.0 - p)
}

/// Report for a single-qubit reduced state.
pub fn qubit_report(rho: &DenseMatrix) -> QubitReport {
    let b = bloch(rho);
    let r = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt().min(1.0);
    QubitReport {
        bloch: b,
        purity: 0.5 * (1.0 + r * r),
        entropy: binary_entropy(0.5 * (1.0 + r)),
        p1: rho.get(1, 1).re.clamp(0.0, 1.0),
    }
}

/// Von Neumann entropy (bits) of any density matrix.
pub fn entropy(rho: &DenseMatrix) -> f64 {
    rho.hermitian_eigen()
        .values()
        .into_iter()
        .filter(|l| *l > 1e-14)
        .map(|l| -l * l.log2())
        .sum()
}

/// Wootters concurrence of a two-qubit density matrix, in `[0, 1]`.
///
/// `C = max(0, λ₁ − λ₂ − λ₃ − λ₄)` where `λᵢ` are the decreasing square roots of
/// the eigenvalues of `√ρ ρ̃ √ρ` and `ρ̃ = (Y⊗Y) ρ* (Y⊗Y)`.
pub fn concurrence(rho: &DenseMatrix) -> f64 {
    assert_eq!(rho.dim, 4, "concurrence is defined for two qubits");
    let mut y = DenseMatrix::zeros(2);
    y.set(0, 1, C64::new(0.0, -1.0));
    y.set(1, 0, C64::new(0.0, 1.0));
    let yy = y.kron(&y);
    let tilde = yy.mul(&rho.conj()).mul(&yy);
    let sqrt_rho = rho.hermitian_eigen().apply(|x| x.max(0.0).sqrt());
    let mut m = sqrt_rho.mul(&tilde).mul(&sqrt_rho);
    // Symmetrize against rounding before the Hermitian solver.
    let md = m.dagger();
    for (a, b) in m.data.iter_mut().zip(&md.data) {
        *a = (*a + *b) * 0.5;
    }
    let mut l: Vec<f64> = m
        .hermitian_eigen()
        .values()
        .into_iter()
        .map(|x| x.max(0.0).sqrt())
        .collect();
    l.sort_by(|a, b| b.total_cmp(a));
    (l[0] - l[1] - l[2] - l[3]).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::StateVector;
    use qf_ir::GateKind;

    #[test]
    fn bell_is_maximally_entangled_product_is_not() {
        let mut s = StateVector::zero(2);
        s.apply_gate(GateKind::H, &[], &[0]).unwrap();
        s.apply_gate(GateKind::Cx, &[], &[0, 1]).unwrap();
        assert!((concurrence(&s.reduced(&[0, 1])) - 1.0).abs() < 1e-9);
        let rep = qubit_report(&s.reduced(&[0]));
        assert!(rep.bloch.iter().all(|x| x.abs() < 1e-12));
        assert!((rep.entropy - 1.0).abs() < 1e-12);

        let mut p = StateVector::zero(2);
        p.apply_gate(GateKind::H, &[], &[0]).unwrap();
        p.apply_gate(GateKind::H, &[], &[1]).unwrap();
        assert!(concurrence(&p.reduced(&[0, 1])) < 1e-9);
        let rep = qubit_report(&p.reduced(&[0]));
        assert!((rep.bloch[0] - 1.0).abs() < 1e-12 && rep.entropy < 1e-12);
    }

    #[test]
    fn y_axis_sign_convention() {
        // S·H|0⟩ = |+i⟩ has Bloch vector (0, 1, 0).
        let mut s = StateVector::zero(1);
        s.apply_gate(GateKind::H, &[], &[0]).unwrap();
        s.apply_gate(GateKind::S, &[], &[0]).unwrap();
        let b = bloch(&s.reduced(&[0]));
        assert!((b[1] - 1.0).abs() < 1e-12, "{b:?}");
    }

    #[test]
    fn ghz_entropy_is_one_bit_for_any_cut() {
        let mut s = StateVector::zero(3);
        s.apply_gate(GateKind::H, &[], &[0]).unwrap();
        s.apply_gate(GateKind::Cx, &[], &[0, 1]).unwrap();
        s.apply_gate(GateKind::Cx, &[], &[0, 2]).unwrap();
        assert!((entropy(&s.reduced(&[0, 1])) - 1.0).abs() < 1e-9);
        // GHZ pairs are separable mixtures: zero pairwise concurrence.
        assert!(concurrence(&s.reduced(&[0, 1])) < 1e-9);
    }
}
