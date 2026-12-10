//! # qf-sim
//!
//! Simulation backends for QF-HDL (manuscript §6.1, §12.2).
//!
//! * [`StateVector`] — pure states, memory `O(2^n)`.
//! * [`DensityMatrix`] — mixed states and CPTP channels, memory `O(4^n)`.
//! * [`engine`] — executes an elaborated [`qf_ir::Circuit`]:
//!   exact **branch enumeration** over measurement outcomes (dynamic circuits
//!   included), seeded sampling, per-shot trajectories as a fallback, and
//!   step-by-step snapshots for the Studio inspector.
//! * [`analysis`] — reduced states, Bloch vectors, von Neumann entropy and
//!   Wootters concurrence.
//! * [`stats`] — Wilson intervals and χ² goodness-of-fit (manuscript §14.1:
//!   shot frequencies are never compared to probabilities by exact equality).
//!
//! The crate performs no I/O and reads no clock; with the `parallel` feature
//! disabled it builds for `wasm32-unknown-unknown`.
//!
//! **Bit-order convention:** amplitude index bit `k` is qubit `k`
//! (little-endian), as in the manuscript's Appendix A.1.

pub mod analysis;
pub mod density;
pub mod engine;
pub mod gates;
pub mod kernels;
pub mod linalg;
pub mod noise;
pub mod state;
pub mod stats;

pub use density::DensityMatrix;
pub use engine::{
    BackendKind, Budget, Engine, ExactDistribution, RunConfig, RunResult, SimError, Snapshot,
};
pub use noise::NoiseModel;
pub use num_complex::Complex64 as C64;
pub use state::StateVector;

/// Bytes required by a statevector of `n` qubits (complex FP64).
pub fn statevector_bytes(n: usize) -> Option<u128> {
    1u128.checked_shl(n as u32).map(|d| d * 16)
}

/// Bytes required by a density matrix of `n` qubits (complex FP64).
pub fn density_bytes(n: usize) -> Option<u128> {
    1u128.checked_shl(2 * n as u32).map(|d| d * 16)
}

#[cfg(test)]
mod tests {
    #[test]
    fn memory_table_matches_manuscript_section_12_2() {
        const GIB: u128 = 1 << 30;
        const MIB: u128 = 1 << 20;
        assert_eq!(super::statevector_bytes(24), Some(256 * MIB));
        assert_eq!(super::statevector_bytes(26), Some(GIB));
        assert_eq!(super::statevector_bytes(28), Some(4 * GIB));
        assert_eq!(super::statevector_bytes(30), Some(16 * GIB));
        assert_eq!(super::density_bytes(14), Some(4 * GIB));
    }
}
