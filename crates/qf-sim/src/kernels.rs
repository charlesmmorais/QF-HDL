//! Amplitude kernels over a flat complex buffer of length `2^n`.
//!
//! All kernels are written in safe Rust. Data parallelism uses disjoint
//! `split_at_mut` halves, so the same code runs sequentially (wasm32) or with
//! `rayon` (feature `parallel`) without `unsafe`.
//!
//! The density-matrix backend reuses these kernels by viewing `ρ` as a vector
//! over `2n` qubits (see [`crate::density`]).

use crate::gates::M2;
use num_complex::Complex64 as C64;

#[cfg(feature = "parallel")]
use rayon::prelude::*;

/// Below this many amplitudes the sequential path is faster than spawning tasks.
#[cfg(feature = "parallel")]
const PAR_THRESHOLD: usize = 1 << 14;

#[inline]
fn pair_update(m: &M2, lo: &mut C64, hi: &mut C64) {
    let a = *lo;
    let b = *hi;
    *lo = m[0][0] * a + m[0][1] * b;
    *hi = m[1][0] * a + m[1][1] * b;
}

/// Apply a single-qubit matrix to qubit `q`.
pub fn apply_1q(amps: &mut [C64], q: usize, m: &M2) {
    if crate::gates::is_diagonal(m) {
        let (d0, d1) = (m[0][0], m[1][1]);
        apply_phase(amps, |i| if i >> q & 1 == 1 { d1 } else { d0 });
        return;
    }
    let stride = 1usize << q;
    let body = |chunk: &mut [C64]| {
        let (lo, hi) = chunk.split_at_mut(stride);
        for (a, b) in lo.iter_mut().zip(hi.iter_mut()) {
            pair_update(m, a, b);
        }
    };
    #[cfg(feature = "parallel")]
    if amps.len() >= PAR_THRESHOLD {
        if amps.len() / (2 * stride) >= rayon::current_num_threads() {
            amps.par_chunks_mut(2 * stride).for_each(body);
        } else {
            for chunk in amps.chunks_mut(2 * stride) {
                let (lo, hi) = chunk.split_at_mut(stride);
                lo.par_iter_mut()
                    .zip(hi.par_iter_mut())
                    .for_each(|(a, b)| pair_update(m, a, b));
            }
        }
        return;
    }
    amps.chunks_mut(2 * stride).for_each(body);
}

/// Apply `m` to `target` on the subspace where every bit in `controls_mask` is set.
pub fn apply_controlled_1q(amps: &mut [C64], controls_mask: usize, target: usize, m: &M2) {
    debug_assert_eq!(controls_mask >> target & 1, 0, "target cannot be a control");
    let stride = 1usize << target;
    let body = |(k, chunk): (usize, &mut [C64])| {
        let base = k * 2 * stride;
        let (lo, hi) = chunk.split_at_mut(stride);
        for (j, (a, b)) in lo.iter_mut().zip(hi.iter_mut()).enumerate() {
            if (base + j) & controls_mask == controls_mask {
                pair_update(m, a, b);
            }
        }
    };
    #[cfg(feature = "parallel")]
    if amps.len() >= PAR_THRESHOLD {
        amps.par_chunks_mut(2 * stride).enumerate().for_each(body);
        return;
    }
    amps.chunks_mut(2 * stride).enumerate().for_each(body);
}

/// Multiply every amplitude by a phase computed from its index.
pub fn apply_phase(amps: &mut [C64], phase: impl Fn(usize) -> C64 + Sync) {
    #[cfg(feature = "parallel")]
    if amps.len() >= PAR_THRESHOLD {
        amps.par_iter_mut()
            .enumerate()
            .for_each(|(i, a)| *a *= phase(i));
        return;
    }
    for (i, a) in amps.iter_mut().enumerate() {
        *a *= phase(i);
    }
}

/// Exchange qubits `a` and `b`.
pub fn apply_swap(amps: &mut [C64], a: usize, b: usize) {
    if a == b {
        return;
    }
    let (ba, bb) = (1usize << a, 1usize << b);
    for i in 0..amps.len() {
        if i & ba != 0 && i & bb == 0 {
            amps.swap(i, i ^ ba ^ bb);
        }
    }
}

/// Probability that qubit `q` reads 1 (assumes a normalized pure state).
pub fn prob_one(amps: &[C64], q: usize) -> f64 {
    let bit = 1usize << q;
    #[cfg(feature = "parallel")]
    if amps.len() >= PAR_THRESHOLD {
        return amps
            .par_iter()
            .enumerate()
            .filter(|(i, _)| i & bit != 0)
            .map(|(_, a)| a.norm_sqr())
            .sum();
    }
    amps.iter()
        .enumerate()
        .filter(|(i, _)| i & bit != 0)
        .map(|(_, a)| a.norm_sqr())
        .sum()
}

/// Squared norm of the buffer.
pub fn norm_sqr(amps: &[C64]) -> f64 {
    #[cfg(feature = "parallel")]
    if amps.len() >= PAR_THRESHOLD {
        return amps.par_iter().map(|a| a.norm_sqr()).sum();
    }
    amps.iter().map(|a| a.norm_sqr()).sum()
}

/// Project qubit `q` onto `outcome` and renormalize by `1/sqrt(p)`.
pub fn collapse(amps: &mut [C64], q: usize, outcome: u8, p: f64) {
    let bit = 1usize << q;
    let want = if outcome == 1 { bit } else { 0 };
    let k = 1.0 / p.sqrt();
    apply_phase(amps, |i| {
        if i & bit == want {
            C64::new(k, 0.0)
        } else {
            C64::new(0.0, 0.0)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates::{H, X};

    #[test]
    fn hadamard_then_cx_gives_bell() {
        let mut v = vec![C64::new(0.0, 0.0); 4];
        v[0] = C64::new(1.0, 0.0);
        apply_1q(&mut v, 0, &H);
        apply_controlled_1q(&mut v, 1, 1, &X);
        let r = std::f64::consts::FRAC_1_SQRT_2;
        assert!((v[0].re - r).abs() < 1e-12 && (v[3].re - r).abs() < 1e-12);
        assert!(v[1].norm() < 1e-12 && v[2].norm() < 1e-12);
    }

    #[test]
    fn swap_moves_basis_state() {
        let mut v = vec![C64::new(0.0, 0.0); 8];
        v[0b001] = C64::new(1.0, 0.0);
        apply_swap(&mut v, 0, 2);
        assert_eq!(v[0b100], C64::new(1.0, 0.0));
    }
}
