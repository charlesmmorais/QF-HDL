//! Small dense complex linear algebra for analysis of reduced states.
//!
//! Hermitian eigen-decomposition uses the real embedding
//! `H = A + iB  ↦  S = [[A, -B], [B, A]]`, which is an algebra homomorphism:
//! `f(S)` embeds `f(H)`. `S` is real symmetric, so the cyclic Jacobi method
//! applies with guaranteed convergence; each eigenvalue of `H` appears twice
//! in `S`.

use num_complex::Complex64 as C64;
use serde::{Deserialize, Serialize};

/// Square complex matrix, row-major.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DenseMatrix {
    pub dim: usize,
    pub data: Vec<C64>,
}

impl DenseMatrix {
    pub fn zeros(dim: usize) -> Self {
        DenseMatrix {
            dim,
            data: vec![C64::new(0.0, 0.0); dim * dim],
        }
    }

    pub fn identity(dim: usize) -> Self {
        let mut m = Self::zeros(dim);
        for i in 0..dim {
            m.data[i * dim + i] = C64::new(1.0, 0.0);
        }
        m
    }

    #[inline]
    pub fn get(&self, r: usize, c: usize) -> C64 {
        self.data[r * self.dim + c]
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: C64) {
        self.data[r * self.dim + c] = v;
    }

    #[inline]
    pub fn add_at(&mut self, r: usize, c: usize, v: C64) {
        self.data[r * self.dim + c] += v;
    }

    pub fn mul(&self, o: &DenseMatrix) -> DenseMatrix {
        assert_eq!(self.dim, o.dim, "dimension mismatch");
        let n = self.dim;
        let mut r = DenseMatrix::zeros(n);
        for i in 0..n {
            for k in 0..n {
                let a = self.get(i, k);
                if a == C64::new(0.0, 0.0) {
                    continue;
                }
                for j in 0..n {
                    r.data[i * n + j] += a * o.get(k, j);
                }
            }
        }
        r
    }

    pub fn dagger(&self) -> DenseMatrix {
        let n = self.dim;
        let mut r = DenseMatrix::zeros(n);
        for i in 0..n {
            for j in 0..n {
                r.set(j, i, self.get(i, j).conj());
            }
        }
        r
    }

    pub fn conj(&self) -> DenseMatrix {
        DenseMatrix {
            dim: self.dim,
            data: self.data.iter().map(C64::conj).collect(),
        }
    }

    pub fn trace(&self) -> C64 {
        (0..self.dim).map(|i| self.get(i, i)).sum()
    }

    /// Kronecker product `self ⊗ o`.
    pub fn kron(&self, o: &DenseMatrix) -> DenseMatrix {
        let (n, m) = (self.dim, o.dim);
        let mut r = DenseMatrix::zeros(n * m);
        for i in 0..n {
            for j in 0..n {
                let a = self.get(i, j);
                for k in 0..m {
                    for l in 0..m {
                        r.set(i * m + k, j * m + l, a * o.get(k, l));
                    }
                }
            }
        }
        r
    }

    /// Maximum absolute entry-wise difference.
    pub fn max_abs_diff(&self, o: &DenseMatrix) -> f64 {
        self.data
            .iter()
            .zip(&o.data)
            .map(|(a, b)| (a - b).norm())
            .fold(0.0, f64::max)
    }

    /// Eigen-decomposition of a Hermitian matrix: ascending eigenvalues and the
    /// matrix function evaluator. Panics in debug builds if not Hermitian.
    pub fn hermitian_eigen(&self) -> HermitianEigen {
        debug_assert!(
            self.max_abs_diff(&self.dagger()) < 1e-9,
            "matrix is not Hermitian"
        );
        let n = self.dim;
        let m = 2 * n;
        let mut s = vec![0.0f64; m * m];
        for i in 0..n {
            for j in 0..n {
                let z = self.get(i, j);
                s[i * m + j] = z.re;
                s[(i + n) * m + (j + n)] = z.re;
                s[i * m + (j + n)] = -z.im;
                s[(i + n) * m + j] = z.im;
            }
        }
        let (vals, vecs) = jacobi_symmetric(s, m);
        HermitianEigen {
            n,
            real_values: vals,
            real_vectors: vecs,
        }
    }
}

/// Result of a Hermitian eigen-decomposition in the real embedding.
#[derive(Debug, Clone)]
pub struct HermitianEigen {
    n: usize,
    real_values: Vec<f64>,
    /// Column-major eigenvectors of the 2n×2n embedding.
    real_vectors: Vec<f64>,
}

impl HermitianEigen {
    /// Eigenvalues of the original Hermitian matrix, ascending.
    pub fn values(&self) -> Vec<f64> {
        let mut v = self.real_values.clone();
        v.sort_by(f64::total_cmp);
        v.chunks(2).map(|p| 0.5 * (p[0] + p[1])).collect()
    }

    /// Apply a scalar function spectrally: returns `f(H)`.
    pub fn apply(&self, f: impl Fn(f64) -> f64) -> DenseMatrix {
        let m = 2 * self.n;
        let mut r = vec![0.0f64; m * m];
        for (k, &lam) in self.real_values.iter().enumerate() {
            let fl = f(lam);
            if fl == 0.0 {
                continue;
            }
            let col = &self.real_vectors[k * m..(k + 1) * m];
            for i in 0..m {
                let vi = col[i] * fl;
                for j in 0..m {
                    r[i * m + j] += vi * col[j];
                }
            }
        }
        let n = self.n;
        let mut out = DenseMatrix::zeros(n);
        for i in 0..n {
            for j in 0..n {
                out.set(i, j, C64::new(r[i * m + j], r[(i + n) * m + j]));
            }
        }
        out
    }
}

/// Cyclic Jacobi eigenvalue algorithm for a real symmetric matrix (row-major).
/// Returns eigenvalues and column-major eigenvectors.
fn jacobi_symmetric(mut a: Vec<f64>, n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut v = vec![0.0f64; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    let scale: f64 = a
        .iter()
        .map(|x| x * x)
        .sum::<f64>()
        .sqrt()
        .max(f64::MIN_POSITIVE);
    for _sweep in 0..100 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| a[i * n + j] * a[i * n + j])
            .sum::<f64>()
            .sqrt();
        if off <= 1e-15 * scale {
            break;
        }
        for p in 0..n {
            for q in (p + 1)..n {
                let apq = a[p * n + q];
                if apq.abs() <= 1e-300 {
                    continue;
                }
                let theta = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let akp = a[k * n + p];
                    let akq = a[k * n + q];
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let apk = a[p * n + k];
                    let aqk = a[q * n + k];
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let vkp = v[k * n + p];
                    let vkq = v[k * n + q];
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let vals: Vec<f64> = (0..n).map(|i| a[i * n + i]).collect();
    // Convert row-major V (columns are eigenvectors) to column-major storage.
    let mut cols = vec![0.0f64; n * n];
    for k in 0..n {
        for i in 0..n {
            cols[k * n + i] = v[i * n + k];
        }
    }
    (vals, cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigenvalues_of_pauli_y_and_sqrt_reconstruction() {
        let mut y = DenseMatrix::zeros(2);
        y.set(0, 1, C64::new(0.0, -1.0));
        y.set(1, 0, C64::new(0.0, 1.0));
        let e = y.hermitian_eigen();
        let v = e.values();
        assert!((v[0] + 1.0).abs() < 1e-12 && (v[1] - 1.0).abs() < 1e-12);
        let sq = y.mul(&y).hermitian_eigen().apply(|x| x.max(0.0).sqrt());
        assert!(sq.max_abs_diff(&DenseMatrix::identity(2)) < 1e-10);
    }

    #[test]
    fn spectral_reconstruction_is_identity_function() {
        let mut h = DenseMatrix::zeros(3);
        let entries = [
            (0, 0, C64::new(2.0, 0.0)),
            (0, 1, C64::new(0.5, -0.3)),
            (1, 0, C64::new(0.5, 0.3)),
            (1, 1, C64::new(-1.0, 0.0)),
            (1, 2, C64::new(0.0, 0.7)),
            (2, 1, C64::new(0.0, -0.7)),
            (2, 2, C64::new(0.25, 0.0)),
        ];
        for (r, c, v) in entries {
            h.set(r, c, v);
        }
        let back = h.hermitian_eigen().apply(|x| x);
        assert!(back.max_abs_diff(&h) < 1e-10);
    }
}
