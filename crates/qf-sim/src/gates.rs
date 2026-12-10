//! Gate matrices. Single-qubit matrices are row-major `[[a, b], [c, d]]`.

use num_complex::Complex64 as C64;
use qf_ir::GateKind;
use std::f64::consts::FRAC_1_SQRT_2;

/// A 2×2 complex matrix.
pub type M2 = [[C64; 2]; 2];

const fn c(re: f64, im: f64) -> C64 {
    C64::new(re, im)
}

pub const I2: M2 = [[c(1.0, 0.0), c(0.0, 0.0)], [c(0.0, 0.0), c(1.0, 0.0)]];
pub const X: M2 = [[c(0.0, 0.0), c(1.0, 0.0)], [c(1.0, 0.0), c(0.0, 0.0)]];
pub const Y: M2 = [[c(0.0, 0.0), c(0.0, -1.0)], [c(0.0, 1.0), c(0.0, 0.0)]];
pub const Z: M2 = [[c(1.0, 0.0), c(0.0, 0.0)], [c(0.0, 0.0), c(-1.0, 0.0)]];
pub const H: M2 = [
    [c(FRAC_1_SQRT_2, 0.0), c(FRAC_1_SQRT_2, 0.0)],
    [c(FRAC_1_SQRT_2, 0.0), c(-FRAC_1_SQRT_2, 0.0)],
];

/// Matrix of a single-qubit gate. Returns `None` for multi-qubit gates.
///
/// Rotations follow the standard convention `R_a(θ) = exp(-i θ σ_a / 2)`.
pub fn matrix_1q(g: GateKind, params: &[f64]) -> Option<M2> {
    let theta = params.first().copied().unwrap_or(0.0);
    let (s, co) = (theta / 2.0).sin_cos();
    Some(match g {
        GateKind::H => H,
        GateKind::X => X,
        GateKind::Y => Y,
        GateKind::Z => Z,
        GateKind::S => [[c(1.0, 0.0), c(0.0, 0.0)], [c(0.0, 0.0), c(0.0, 1.0)]],
        GateKind::Sdg => [[c(1.0, 0.0), c(0.0, 0.0)], [c(0.0, 0.0), c(0.0, -1.0)]],
        GateKind::T => [
            [c(1.0, 0.0), c(0.0, 0.0)],
            [
                c(0.0, 0.0),
                C64::from_polar(1.0, std::f64::consts::FRAC_PI_4),
            ],
        ],
        GateKind::Tdg => [
            [c(1.0, 0.0), c(0.0, 0.0)],
            [
                c(0.0, 0.0),
                C64::from_polar(1.0, -std::f64::consts::FRAC_PI_4),
            ],
        ],
        GateKind::Rx => [[c(co, 0.0), c(0.0, -s)], [c(0.0, -s), c(co, 0.0)]],
        GateKind::Ry => [[c(co, 0.0), c(-s, 0.0)], [c(s, 0.0), c(co, 0.0)]],
        GateKind::Rz => [
            [C64::from_polar(1.0, -theta / 2.0), c(0.0, 0.0)],
            [c(0.0, 0.0), C64::from_polar(1.0, theta / 2.0)],
        ],
        GateKind::Cx | GateKind::Cz | GateKind::Swap => return None,
    })
}

/// Whether the single-qubit matrix is diagonal (enables the phase-only kernel).
pub fn is_diagonal(m: &M2) -> bool {
    m[0][1] == C64::new(0.0, 0.0) && m[1][0] == C64::new(0.0, 0.0)
}

/// Element-wise complex conjugate.
pub fn conj(m: &M2) -> M2 {
    [
        [m[0][0].conj(), m[0][1].conj()],
        [m[1][0].conj(), m[1][1].conj()],
    ]
}

/// Conjugate transpose.
pub fn dagger(m: &M2) -> M2 {
    [
        [m[0][0].conj(), m[1][0].conj()],
        [m[0][1].conj(), m[1][1].conj()],
    ]
}

/// Matrix product `a · b`.
pub fn mul(a: &M2, b: &M2) -> M2 {
    let mut r = [[C64::new(0.0, 0.0); 2]; 2];
    for (i, row) in r.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = a[i][0] * b[0][j] + a[i][1] * b[1][j];
        }
    }
    r
}

/// Scale a matrix.
pub fn scale(m: &M2, k: f64) -> M2 {
    [[m[0][0] * k, m[0][1] * k], [m[1][0] * k, m[1][1] * k]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &M2, b: &M2) -> bool {
        (0..2).all(|i| (0..2).all(|j| (a[i][j] - b[i][j]).norm() < 1e-12))
    }

    #[test]
    fn single_qubit_gates_are_unitary_and_adjoints_invert() {
        for g in GateKind::ALL.into_iter().filter(|g| g.arity() == 1) {
            let p = [0.731];
            let m = matrix_1q(g, &p).unwrap();
            assert!(close(&mul(&m, &dagger(&m)), &I2), "{g} not unitary");
            let (ga, pa) = g.adjoint(&p);
            let ma = matrix_1q(ga, &pa).unwrap();
            assert!(close(&mul(&m, &ma), &I2), "adjoint of {g} wrong");
        }
    }

    #[test]
    fn hh_and_xx_are_identity() {
        assert!(close(&mul(&H, &H), &I2));
        assert!(close(&mul(&X, &X), &I2));
    }
}
