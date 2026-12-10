//! Noise models (manuscript §6.1 CPTP channels; §9 warns against modelling QEC
//! as an arbitrary error-rate reduction — this module only models physical
//! depolarizing and readout errors, and requires the density-matrix backend).

use std::collections::BTreeMap;

use qf_ir::GateKind;
use serde::{Deserialize, Serialize};

use crate::engine::SimError;
use crate::gates::{self, M2};

/// Per-capability depolarizing errors and a readout flip probability.
///
/// Keys are fabric capability names (`"h"`, `"cx"`, …) so that the model can be
/// derived directly from `error <name> = <p>;` fabric declarations.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NoiseModel {
    #[serde(default)]
    pub gate_error: BTreeMap<String, f64>,
    #[serde(default)]
    pub measure_error: f64,
}

impl NoiseModel {
    /// An ideal model (no noise).
    pub fn ideal() -> Self {
        Self::default()
    }

    pub fn is_ideal(&self) -> bool {
        self.measure_error == 0.0 && self.gate_error.values().all(|p| *p == 0.0)
    }

    /// Depolarizing probability applied after gate `g`.
    pub fn error_for(&self, g: GateKind) -> f64 {
        self.gate_error.get(g.capability()).copied().unwrap_or(0.0)
    }

    /// Reject probabilities outside `[0, 1]` or non-finite values.
    pub fn validate(&self) -> Result<(), SimError> {
        let bad = |p: f64| !(p.is_finite() && (0.0..=1.0).contains(&p));
        if bad(self.measure_error) {
            return Err(SimError::InvalidConfig(format!(
                "measure_error {} is not a probability",
                self.measure_error
            )));
        }
        if let Some((k, p)) = self.gate_error.iter().find(|(_, p)| bad(**p)) {
            return Err(SimError::InvalidConfig(format!(
                "error for `{k}` = {p} is not a probability"
            )));
        }
        Ok(())
    }

    /// Risk proxy of manuscript §7.2: `Σ_i −ln(1 − e_i)`, assuming independent failures.
    pub fn risk_term(p: f64) -> f64 {
        -(1.0 - p).ln()
    }
}

/// Kraus operators of the single-qubit depolarizing channel with total error `p`.
pub fn depolarizing_1q(p: f64) -> Vec<M2> {
    vec![
        gates::scale(&gates::I2, (1.0 - p).sqrt()),
        gates::scale(&gates::X, (p / 3.0).sqrt()),
        gates::scale(&gates::Y, (p / 3.0).sqrt()),
        gates::scale(&gates::Z, (p / 3.0).sqrt()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_complex::Complex64 as C64;

    #[test]
    fn depolarizing_is_trace_preserving() {
        let ks = depolarizing_1q(0.2);
        let sum = ks.iter().fold([[C64::new(0.0, 0.0); 2]; 2], |acc, k| {
            let kk = gates::mul(&gates::dagger(k), k);
            [
                [acc[0][0] + kk[0][0], acc[0][1] + kk[0][1]],
                [acc[1][0] + kk[1][0], acc[1][1] + kk[1][1]],
            ]
        });
        for (i, row) in sum.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                let e = if i == j { 1.0 } else { 0.0 };
                assert!((v - C64::new(e, 0.0)).norm() < 1e-12);
            }
        }
    }

    #[test]
    fn validation_rejects_bad_probabilities() {
        let mut m = NoiseModel::ideal();
        m.gate_error.insert("cx".into(), 1.5);
        assert!(m.validate().is_err());
        m.gate_error.insert("cx".into(), f64::NAN);
        assert!(m.validate().is_err());
    }
}
