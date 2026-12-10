//! Golden tests reproducing the manuscript's ideal-physics cases
//! (§14.1 minimal suite, Appendix A and A.1) on the simulation engine.

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_4};

use qf_ir::{BinOp, CExpr, Circuit, GateKind, Op, OpKind, Output, QubitInfo};
use qf_sim::{
    BackendKind, C64, Engine, NoiseModel, RunConfig, SimError, StateVector, engine::Method, stats,
};

const TOL: f64 = 1e-12;

fn qubit(name: &str) -> QubitInfo {
    QubitInfo {
        name: name.into(),
        port: None,
        input: false,
    }
}

fn input(name: &str) -> QubitInfo {
    QubitInfo {
        input: true,
        ..qubit(name)
    }
}

fn g(gate: GateKind, qs: &[u32]) -> Op {
    Op::gate(gate, qs.to_vec())
}

fn measure(q: u32, b: u32) -> Op {
    Op::new(OpKind::Measure { qubit: q, bit: b })
}

fn discard(q: u32) -> Op {
    Op::new(OpKind::Discard { qubit: q })
}

fn bit_is_one(bit: u32) -> CExpr {
    CExpr::Binary {
        op: BinOp::Eq,
        a: Box::new(CExpr::Bit { bit }),
        b: Box::new(CExpr::Int { v: 1 }),
    }
}

fn exact(c: &Circuit) -> Vec<(String, f64)> {
    Engine::run(c, &RunConfig::default())
        .expect("run")
        .exact
        .expect("exact")
        .outcomes
}

fn assert_dist(got: &[(String, f64)], want: &[(&str, f64)]) {
    let got: Vec<(String, f64)> = got.iter().filter(|(_, p)| *p > TOL).cloned().collect();
    assert_eq!(got.len(), want.len(), "outcomes {got:?} vs {want:?}");
    for ((k, p), (wk, wp)) in got.iter().zip(want) {
        assert_eq!(k, wk);
        assert!((p - wp).abs() < 1e-9, "{k}: {p} vs {wp}");
    }
}

fn single(name: &str, ops: Vec<Op>) -> Circuit {
    let mut c = Circuit::new(name);
    c.qubits = vec![qubit("q")];
    c.bits = vec!["result".into()];
    c.ops = ops;
    c.output = Output::Bits(vec![0]);
    c
}

fn bell(extra: Vec<Op>) -> Circuit {
    let mut c = Circuit::new("Bell");
    c.qubits = vec![qubit("a"), qubit("b")];
    c.bits = vec!["result[0]".into(), "result[1]".into()];
    c.ops = vec![g(GateKind::H, &[0]), g(GateKind::Cx, &[0, 1])];
    c.ops.extend(extra);
    c.ops
        .extend([measure(0, 0), measure(1, 1), discard(0), discard(1)]);
    c.output = Output::Bits(vec![0, 1]);
    c
}

#[test]
fn hh_and_xx_are_identity() {
    for gate in [GateKind::H, GateKind::X] {
        let c = single(
            "Id",
            vec![g(gate, &[0]), g(gate, &[0]), measure(0, 0), discard(0)],
        );
        assert_dist(&exact(&c), &[("0", 1.0)]);
    }
}

#[test]
fn hadamard_on_zero_and_chi_square_criterion() {
    let c = single("H", vec![g(GateKind::H, &[0]), measure(0, 0), discard(0)]);
    assert_dist(&exact(&c), &[("0", 0.5), ("1", 0.5)]);
    let r = Engine::run(
        &c,
        &RunConfig {
            shots: 20_000,
            ..RunConfig::default()
        },
    )
    .unwrap();
    let obs = [r.counts["0"], r.counts["1"]];
    assert!(
        stats::chi_square(&obs, &[0.5, 0.5]).consistent(1e-3),
        "{obs:?}"
    );
}

#[test]
fn bell_z_and_x_correlations() {
    assert_dist(&exact(&bell(vec![])), &[("00", 0.5), ("11", 0.5)]);
    let x_basis = bell(vec![g(GateKind::H, &[0]), g(GateKind::H, &[1])]);
    assert_dist(&exact(&x_basis), &[("00", 0.5), ("11", 0.5)]);
}

#[test]
fn ghz_n_equiprobable_extremes() {
    for n in 2..=6u32 {
        let mut c = Circuit::new("GHZ");
        c.qubits = (0..n).map(|i| qubit(&format!("q[{i}]"))).collect();
        c.bits = (0..n).map(|i| format!("result[{i}]")).collect();
        c.ops.push(g(GateKind::H, &[0]));
        for i in 1..n {
            c.ops.push(g(GateKind::Cx, &[0, i]));
        }
        for i in 0..n {
            c.ops.push(measure(i, i));
        }
        for i in 0..n {
            c.ops.push(discard(i));
        }
        c.output = Output::Bits((0..n).collect());
        let zeros = "0".repeat(n as usize);
        let ones = "1".repeat(n as usize);
        assert_dist(&exact(&c), &[(zeros.as_str(), 0.5), (ones.as_str(), 0.5)]);
    }
}

/// §5.3 ResetByFeedback: ideal result is zero.
#[test]
fn feedback_reset_is_deterministic_zero() {
    let mut c = single(
        "ResetByFeedback",
        vec![
            g(GateKind::H, &[0]),
            measure(0, 0),
            Op::new(OpKind::If {
                cond: bit_is_one(0),
                then_ops: vec![g(GateKind::X, &[0])],
                else_ops: vec![],
            }),
            measure(0, 1),
            discard(0),
        ],
    );
    c.bits = vec!["m".into(), "result".into()];
    c.output = Output::Bits(vec![1]);
    assert_dist(&exact(&c), &[("0", 1.0)]);
    let r = Engine::run(&c, &RunConfig::default()).unwrap();
    assert_eq!(r.method, Method::ExactThenSample);
    assert_eq!(r.exact.unwrap().branches, 2);
}

/// §5.4 Echo: Prepare then adjoint Prepare returns to |0⟩.
#[test]
fn echo_adjoint_returns_zero() {
    let prep = [
        Op::gate(GateKind::H, vec![0]),
        Op::gate_p(GateKind::Rz, vec![FRAC_PI_4], vec![0]),
    ];
    let mut ops: Vec<Op> = prep.to_vec();
    for op in prep.iter().rev() {
        if let OpKind::Gate {
            gate,
            params,
            qubits,
        } = &op.kind
        {
            let (ga, pa) = gate.adjoint(params);
            ops.push(Op::gate_p(ga, pa, qubits.clone()));
        }
    }
    ops.extend([measure(0, 0), discard(0)]);
    assert_dist(&exact(&single("Echo", ops)), &[("0", 1.0)]);
}

/// §8.2 Teleport, with `src` as an input qubit and optionally an external reference.
fn teleport(with_reference: bool) -> Circuit {
    let mut c = Circuit::new("Teleport");
    c.qubits = vec![input("src"), qubit("a"), qubit("b")];
    if with_reference {
        c.qubits.push(input("ref"));
    }
    c.bits = vec!["mz".into(), "mx".into()];
    c.ops = vec![
        g(GateKind::H, &[1]),
        g(GateKind::Cx, &[1, 2]),
        g(GateKind::Cx, &[0, 1]),
        g(GateKind::H, &[0]),
        measure(0, 0),
        measure(1, 1),
        Op::new(OpKind::If {
            cond: bit_is_one(1),
            then_ops: vec![g(GateKind::X, &[2])],
            else_ops: vec![],
        }),
        Op::new(OpKind::If {
            cond: bit_is_one(0),
            then_ops: vec![g(GateKind::Z, &[2])],
            else_ops: vec![],
        }),
        discard(0),
        discard(1),
    ];
    c.output = Output::Qubits(if with_reference { vec![2, 3] } else { vec![2] });
    c
}

/// Appendix A.1 / §8.2 test: six pure states, all four branches equiprobable,
/// output channel is the identity (fidelity 1).
#[test]
fn teleportation_of_six_reference_states() {
    let v = FRAC_1_SQRT_2;
    let states: [[[f64; 2]; 2]; 6] = [
        [[1.0, 0.0], [0.0, 0.0]],
        [[0.0, 0.0], [1.0, 0.0]],
        [[v, 0.0], [v, 0.0]],
        [[v, 0.0], [-v, 0.0]],
        [[v, 0.0], [0.0, v]],
        [[v, 0.0], [0.0, -v]],
    ];
    for psi in states {
        let cfg = RunConfig {
            input_amplitudes: Some(psi.to_vec()),
            ..RunConfig::default()
        };
        let r = Engine::run(&teleport(false), &cfg).unwrap();
        let ex = r.exact.unwrap();
        assert_eq!(ex.branches, 4);
        for (_, p) in &ex.outcomes {
            assert!((p - 0.25).abs() < TOL);
        }
        let rho = r.output_state.unwrap().rho;
        let a = [
            C64::new(psi[0][0], psi[0][1]),
            C64::new(psi[1][0], psi[1][1]),
        ];
        for i in 0..2 {
            for j in 0..2 {
                assert!((rho.get(i, j) - a[i] * a[j].conj()).norm() < 1e-12);
            }
        }
    }
}

/// Strong test (§8.2): entanglement between `src` and an external reference is
/// transferred to `b` — the output (b, ref) is exactly a Bell state.
#[test]
fn teleportation_preserves_external_entanglement() {
    let v = FRAC_1_SQRT_2;
    // Inputs ordered (src, ref): (|00⟩ + |11⟩)/√2.
    let cfg = RunConfig {
        input_amplitudes: Some(vec![[v, 0.0], [0.0, 0.0], [0.0, 0.0], [v, 0.0]]),
        ..RunConfig::default()
    };
    let out = Engine::run(&teleport(true), &cfg)
        .unwrap()
        .output_state
        .unwrap();
    let mut bell = StateVector::zero(2);
    bell.apply_gate(GateKind::H, &[], &[0]).unwrap();
    bell.apply_gate(GateKind::Cx, &[], &[0, 1]).unwrap();
    assert!(out.rho.max_abs_diff(&bell.reduced(&[0, 1])) < 1e-12);
    assert!((qf_sim::analysis::concurrence(&out.rho) - 1.0).abs() < 1e-9);
}

/// Appendix A: CX(0,2) = SWAP(0,1) · CX(1,2) · SWAP(0,1) on all 8 basis states.
#[test]
fn appendix_a_routing_equivalence_line3() {
    for k in 0..8usize {
        let mut amps = vec![C64::new(0.0, 0.0); 8];
        amps[k] = C64::new(1.0, 0.0);
        let mut direct = StateVector::from_amplitudes(amps.clone()).unwrap();
        direct.apply_gate(GateKind::Cx, &[], &[0, 2]).unwrap();
        let mut routed = StateVector::from_amplitudes(amps).unwrap();
        routed.apply_gate(GateKind::Swap, &[], &[0, 1]).unwrap();
        routed.apply_gate(GateKind::Cx, &[], &[1, 2]).unwrap();
        routed.apply_gate(GateKind::Swap, &[], &[0, 1]).unwrap();
        assert!((direct.inner(&routed) - C64::new(1.0, 0.0)).norm() < TOL);
    }
}

/// Appendix A.1: line-4 routing, with and without restored layout.
#[test]
fn appendix_a1_routing_equivalence_line4() {
    for k in 0..16usize {
        let mut amps = vec![C64::new(0.0, 0.0); 16];
        amps[k] = C64::new(1.0, 0.0);
        let base = StateVector::from_amplitudes(amps).unwrap();
        let mut forward = base.clone();
        forward.apply_gate(GateKind::Swap, &[], &[0, 1]).unwrap();
        forward.apply_gate(GateKind::Swap, &[], &[1, 2]).unwrap();
        forward.apply_gate(GateKind::Cx, &[], &[2, 3]).unwrap();
        let mut expected = base.clone();
        expected.apply_gate(GateKind::Cx, &[], &[0, 3]).unwrap();
        let mut permuted = expected.clone();
        permuted.apply_gate(GateKind::Swap, &[], &[0, 1]).unwrap();
        permuted.apply_gate(GateKind::Swap, &[], &[1, 2]).unwrap();
        assert!((forward.inner(&permuted) - C64::new(1.0, 0.0)).norm() < TOL);
        let mut restored = forward;
        restored.apply_gate(GateKind::Swap, &[], &[1, 2]).unwrap();
        restored.apply_gate(GateKind::Swap, &[], &[0, 1]).unwrap();
        assert!((restored.inner(&expected) - C64::new(1.0, 0.0)).norm() < TOL);
    }
}

/// Appendix A: cyclic history state with T = 2 and U = X is invariant under
/// X_C ⊗ X_S, and both clock-conditioned states have probability 1/2.
#[test]
fn appendix_a_cyclic_relational_history() {
    let mut psi = StateVector::zero(2);
    psi.apply_gate(GateKind::H, &[], &[0]).unwrap();
    psi.apply_gate(GateKind::Cx, &[], &[0, 1]).unwrap();
    let mut shifted = psi.clone();
    shifted.apply_gate(GateKind::X, &[], &[0]).unwrap();
    shifted.apply_gate(GateKind::X, &[], &[1]).unwrap();
    assert!((psi.inner(&shifted) - C64::new(1.0, 0.0)).norm() < TOL);
    for t in 0..2u8 {
        let mut cond = psi.clone();
        let p = cond.project(0, t);
        assert!((p - 0.5).abs() < TOL);
        let r = cond.reduced(&[1]);
        assert!((r.get(t as usize, t as usize).re - 1.0).abs() < TOL);
    }
}

#[test]
fn noise_degrades_bell_and_readout_errors_flip_bits() {
    let mut noise = NoiseModel::ideal();
    noise.gate_error.insert("cx".into(), 0.1);
    let cfg = RunConfig {
        noise: noise.clone(),
        ..RunConfig::default()
    };
    let r = Engine::run(&bell(vec![]), &cfg).unwrap();
    assert_eq!(r.backend, BackendKind::DensityMatrix);
    let ex = r.exact.unwrap().outcomes;
    let p_wrong: f64 = ex
        .iter()
        .filter(|(k, _)| k == "01" || k == "10")
        .map(|(_, p)| p)
        .sum();
    // 8 of the 15 two-qubit Paulis flip exactly one Z-parity: p_wrong = 0.1 · 8/15.
    assert!((p_wrong - 0.1 * 8.0 / 15.0).abs() < 1e-12, "{p_wrong}");

    let mut ro = NoiseModel::ideal();
    ro.measure_error = 0.25;
    let c = single("Zero", vec![measure(0, 0), discard(0)]);
    let r = Engine::run(
        &c,
        &RunConfig {
            noise: ro,
            ..RunConfig::default()
        },
    )
    .unwrap();
    assert_dist(&r.exact.unwrap().outcomes, &[("0", 0.75), ("1", 0.25)]);

    let sv = RunConfig {
        noise,
        backend: BackendKind::StateVector,
        ..RunConfig::default()
    };
    assert!(matches!(
        Engine::run(&bell(vec![]), &sv),
        Err(SimError::InvalidConfig(_))
    ));
}

#[test]
fn runs_are_reproducible_from_the_seed() {
    let c = bell(vec![]);
    let cfg = RunConfig {
        shots: 5000,
        seed: 42,
        ..RunConfig::default()
    };
    let a = Engine::run(&c, &cfg).unwrap();
    let b = Engine::run(&c, &cfg).unwrap();
    assert_eq!(a.counts, b.counts);
    let other = Engine::run(&c, &RunConfig { seed: 43, ..cfg }).unwrap();
    assert_ne!(a.counts, other.counts);
}

#[test]
fn memory_budget_is_enforced_before_allocation() {
    let mut c = Circuit::new("Big");
    c.qubits = (0..40).map(|i| qubit(&format!("q[{i}]"))).collect();
    let err = Engine::run(&c, &RunConfig::default()).unwrap_err();
    assert!(
        matches!(err, SimError::BudgetExceeded { qubits: 40, .. }),
        "{err}"
    );
}

#[test]
fn trajectory_fallback_agrees_statistically_with_exact() {
    // 8 independent mid-circuit measurements → 256 branches; a budget of 16 forces the fallback.
    let n = 8u32;
    let mut c = Circuit::new("Coins");
    c.qubits = (0..n).map(|i| qubit(&format!("q[{i}]"))).collect();
    c.bits = (0..n).map(|i| format!("m[{i}]")).collect();
    for i in 0..n {
        c.ops.push(g(GateKind::H, &[i]));
        c.ops.push(measure(i, i));
    }
    c.output = Output::Bits(vec![0]);
    let mut cfg = RunConfig {
        shots: 4000,
        ..RunConfig::default()
    };
    cfg.budget.max_branches = 16;
    let r = Engine::run(&c, &cfg).unwrap();
    assert_eq!(r.method, Method::Trajectories);
    let obs = [
        r.counts.get("0").copied().unwrap_or(0),
        r.counts.get("1").copied().unwrap_or(0),
    ];
    assert!(
        stats::chi_square(&obs, &[0.5, 0.5]).consistent(1e-3),
        "{obs:?}"
    );
}

#[test]
fn step_snapshots_show_entanglement_appearing() {
    let cfg = RunConfig {
        record_steps: true,
        ..RunConfig::default()
    };
    let r = Engine::run(&bell(vec![]), &cfg).unwrap();
    assert_eq!(r.steps[0].label, "initial state");
    let after_cx = r.steps.iter().find(|s| s.label.starts_with("cx")).unwrap();
    let conc = after_cx.concurrence.as_ref().unwrap();
    assert!((conc[0][1] - 1.0).abs() < 1e-9);
    assert!(after_cx.qubits[0].entropy > 0.999);
}
