//! # qf-ir
//!
//! Intermediate representations shared by the QF-HDL toolchain.
//!
//! * [`circuit`] — a structured, elaborated circuit (static loops already unrolled,
//!   classical control kept as structured `If`). Used both for *logical* programs
//!   (qubits are program identities) and *physical* plans (qubits are fabric sites).
//! * [`ssa`] — the linear SSA form proposed in manuscript §6.2 (`%q1 = q.h %q0`),
//!   with an independent verifier enforcing single use of every quantum value.
//! * [`effects`] — the effect lattice `U A M D C Q R O` of manuscript §6.2.

pub mod circuit;
pub mod effects;
pub mod ssa;

pub use circuit::*;
pub use effects::{Effect, EffectSet};
