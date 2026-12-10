//! Seeded runs must reproduce across releases and dependency updates.
//!
//! `runs_are_reproducible_from_the_seed` (manuscript.rs) shows that one build
//! repeats itself. These tests pin the actual results for fixed seeds, on every
//! path that draws random numbers: sampling from the exact distribution, per-shot
//! trajectories, noise, and the trajectory recorded for the Studio inspector. A
//! change in the generator, in `seed_from_u64` or in how a float is drawn breaks
//! them. Such a change silently invalidates published seeds, so it must be a
//! deliberate, documented decision, never a side effect of `cargo update`.

use std::collections::BTreeMap;

use qf_ir::{Circuit, GateKind, Op, OpKind, Output, QubitInfo};
use qf_sim::{Engine, RunConfig, engine::Method};

fn qubit(name: &str) -> QubitInfo {
    QubitInfo {
        name: name.into(),
        port: None,
        input: false,
    }
}

fn g(gate: GateKind, qs: &[u32]) -> Op {
    Op::gate(gate, qs.to_vec())
}

fn measure(q: u32, b: u32) -> Op {
    Op::new(OpKind::Measure { qubit: q, bit: b })
}

/// `n` qubits, each put in |+⟩ and measured: 2ⁿ equiprobable outcomes, and
/// 2ⁿ branches for the exact enumerator.
fn coins(n: u32) -> Circuit {
    let mut c = Circuit::new("Coins");
    c.qubits = (0..n).map(|i| qubit(&format!("q[{i}]"))).collect();
    c.bits = (0..n).map(|i| format!("m[{i}]")).collect();
    for i in 0..n {
        c.ops.push(g(GateKind::H, &[i]));
        c.ops.push(measure(i, i));
    }
    c.output = Output::Bits((0..n).collect());
    c
}

fn counts(pairs: &[(&str, u64)]) -> BTreeMap<String, u64> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

fn show(name: &str, got: &BTreeMap<String, u64>) {
    let pairs: Vec<String> = got.iter().map(|(k, v)| format!("(\"{k}\", {v})")).collect();
    println!("{name}: &[{}]", pairs.join(", "));
}

#[test]
fn exact_then_sample_counts_are_pinned() {
    let cfg = RunConfig {
        shots: 1000,
        seed: 7,
        ..RunConfig::default()
    };
    let r = Engine::run(&coins(3), &cfg).unwrap();
    assert_eq!(r.method, Method::ExactThenSample);
    show("exact_then_sample", &r.counts);
    assert_eq!(r.counts, counts(PINNED_EXACT_THEN_SAMPLE));
}

#[test]
fn trajectory_counts_are_pinned() {
    let mut cfg = RunConfig {
        shots: 1000,
        seed: 7,
        ..RunConfig::default()
    };
    cfg.budget.max_branches = 4;
    let r = Engine::run(&coins(3), &cfg).unwrap();
    assert_eq!(r.method, Method::Trajectories);
    show("trajectories", &r.counts);
    assert_eq!(r.counts, counts(PINNED_TRAJECTORIES));
}

#[test]
fn noisy_trajectory_counts_are_pinned() {
    let mut cfg = RunConfig {
        shots: 1000,
        seed: 7,
        ..RunConfig::default()
    };
    cfg.budget.max_branches = 4;
    cfg.noise.gate_error.insert("h".into(), 0.2);
    cfg.noise.measure_error = 0.1;
    let r = Engine::run(&coins(3), &cfg).unwrap();
    assert_eq!(r.method, Method::Trajectories);
    show("noisy_trajectories", &r.counts);
    assert_eq!(r.counts, counts(PINNED_NOISY_TRAJECTORIES));
}

#[test]
fn recorded_trajectory_is_pinned() {
    let cfg = RunConfig {
        shots: 1,
        seed: 7,
        record_steps: true,
        ..RunConfig::default()
    };
    let r = Engine::run(&coins(8), &cfg).unwrap();
    let last = r.steps.last().expect("steps");
    let bits: String = last
        .bits
        .iter()
        .map(|b| match b {
            0 => '0',
            1 => '1',
            _ => '-',
        })
        .collect();
    println!("recorded_trajectory: {bits}");
    assert_eq!(bits, PINNED_RECORDED_TRAJECTORY);
}

// Values recorded with rand 0.9 / rand_chacha 0.9 (ChaCha8, `seed_from_u64`).
const PINNED_EXACT_THEN_SAMPLE: &[(&str, u64)] = &[
    ("000", 132),
    ("001", 114),
    ("010", 134),
    ("011", 139),
    ("100", 125),
    ("101", 117),
    ("110", 109),
    ("111", 130),
];
const PINNED_TRAJECTORIES: &[(&str, u64)] = &[
    ("000", 126),
    ("001", 112),
    ("010", 126),
    ("011", 121),
    ("100", 130),
    ("101", 109),
    ("110", 141),
    ("111", 135),
];
const PINNED_NOISY_TRAJECTORIES: &[(&str, u64)] = &[
    ("000", 111),
    ("001", 155),
    ("010", 129),
    ("011", 120),
    ("100", 122),
    ("101", 125),
    ("110", 109),
    ("111", 129),
];
const PINNED_RECORDED_TRAJECTORY: &str = "10110101";
