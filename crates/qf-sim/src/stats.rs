//! Statistical criteria for comparing shot counts with predicted probabilities
//! (manuscript §14.1: never compare frequencies with probabilities by exact
//! equality; use criteria fixed in advance).

use serde::{Deserialize, Serialize};

/// Wilson score interval for a binomial proportion `k/n` at normal quantile `z`.
pub fn wilson(k: u64, n: u64, z: f64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let n = n as f64;
    let p = k as f64 / n;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let centre = (p + z2 / (2.0 * n)) / denom;
    let half = z * ((p * (1.0 - p) + z2 / (4.0 * n)) / n).sqrt() / denom;
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

/// Result of a χ² goodness-of-fit test.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ChiSquare {
    pub statistic: f64,
    pub dof: u32,
    pub p_value: f64,
}

impl ChiSquare {
    /// Whether the observation is consistent with the prediction at level `alpha`.
    pub fn consistent(&self, alpha: f64) -> bool {
        self.p_value >= alpha
    }
}

/// χ² goodness of fit of `observed` counts against `expected` probabilities.
///
/// Bins with expected count below 5 are pooled (standard validity condition).
/// Observed counts in bins with zero expected probability make the test fail
/// with `p = 0`.
pub fn chi_square(observed: &[u64], expected: &[f64]) -> ChiSquare {
    assert_eq!(observed.len(), expected.len(), "bin count mismatch");
    let n: u64 = observed.iter().sum();
    if n == 0 {
        return ChiSquare {
            statistic: 0.0,
            dof: 0,
            p_value: 1.0,
        };
    }
    let nf = n as f64;
    if observed
        .iter()
        .zip(expected)
        .any(|(o, e)| *o > 0 && *e <= 0.0)
    {
        return ChiSquare {
            statistic: f64::INFINITY,
            dof: 0,
            p_value: 0.0,
        };
    }
    let mut bins: Vec<(f64, f64)> = Vec::new();
    let (mut pool_o, mut pool_e) = (0.0, 0.0);
    for (o, e) in observed.iter().zip(expected) {
        let ec = e * nf;
        if ec <= 0.0 {
            continue;
        }
        if ec < 5.0 {
            pool_o += *o as f64;
            pool_e += ec;
        } else {
            bins.push((*o as f64, ec));
        }
    }
    if pool_e > 0.0 {
        bins.push((pool_o, pool_e));
    }
    if bins.len() < 2 {
        return ChiSquare {
            statistic: 0.0,
            dof: 0,
            p_value: 1.0,
        };
    }
    let stat: f64 = bins.iter().map(|(o, e)| (o - e) * (o - e) / e).sum();
    let dof = (bins.len() - 1) as u32;
    ChiSquare {
        statistic: stat,
        dof,
        p_value: gamma_q(f64::from(dof) / 2.0, stat / 2.0),
    }
}

/// Total variation distance between two distributions.
pub fn total_variation(p: &[f64], q: &[f64]) -> f64 {
    0.5 * p.iter().zip(q).map(|(a, b)| (a - b).abs()).sum::<f64>()
}

fn ln_gamma(x: f64) -> f64 {
    // Lanczos approximation (g = 7, n = 9), accurate to ~1e-15.
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        let pi = std::f64::consts::PI;
        return (pi / (pi * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Regularized upper incomplete gamma `Q(a, x)`.
pub fn gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x < a + 1.0 {
        // Series for P, then Q = 1 − P.
        let mut sum = 1.0 / a;
        let mut del = sum;
        let mut ap = a;
        for _ in 0..1000 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        let p = sum * (-x + a * x.ln() - ln_gamma(a)).exp();
        (1.0 - p).clamp(0.0, 1.0)
    } else {
        // Continued fraction (modified Lentz).
        let tiny = 1e-300;
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / tiny;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..1000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        ((-x + a * x.ln() - ln_gamma(a)).exp() * h).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chi_square_p_values_match_tables() {
        // χ²(1) = 3.841 ↔ p = 0.05; χ²(3) = 7.815 ↔ p = 0.05.
        assert!((gamma_q(0.5, 3.841_459 / 2.0) - 0.05).abs() < 1e-5);
        assert!((gamma_q(1.5, 7.814_728 / 2.0) - 0.05).abs() < 1e-5);
    }

    #[test]
    fn fair_coin_is_consistent_biased_is_not() {
        let ok = chi_square(&[498, 502], &[0.5, 0.5]);
        assert!(ok.consistent(0.01));
        let bad = chi_square(&[600, 400], &[0.5, 0.5]);
        assert!(!bad.consistent(0.01));
        let impossible = chi_square(&[10, 1], &[1.0, 0.0]);
        assert_eq!(impossible.p_value, 0.0);
    }

    #[test]
    fn wilson_contains_true_value() {
        let (lo, hi) = wilson(500, 1000, 1.96);
        assert!(lo < 0.5 && 0.5 < hi && hi - lo < 0.07);
    }
}
