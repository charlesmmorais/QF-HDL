//! Every decomposition rule and every realization is an identity up to
//! global phase, checked on the simulator for several native sets.

use std::f64::consts::PI;

use qf_compile::native::{Realizer, Step, rules};
use qf_fabric::Fabric;
use qf_ir::GateKind;
use qf_sim::{C64, StateVector};
use qf_syntax::parse;

/// A fixed, generic 2-qubit state (no symmetry that could hide errors).
fn probe() -> StateVector {
    let raw = [(0.3, 0.1), (-0.2, 0.5), (0.4, -0.35), (0.15, 0.25)];
    let norm: f64 = raw.iter().map(|(a, b)| a * a + b * b).sum::<f64>().sqrt();
    StateVector::from_amplitudes(
        raw.iter()
            .map(|(a, b)| C64::new(a / norm, b / norm))
            .collect(),
    )
    .unwrap()
}

fn run(steps: &[(GateKind, Vec<f64>, Vec<u32>)]) -> StateVector {
    let mut s = probe();
    for (g, p, q) in steps {
        s.apply_gate(*g, p, q).unwrap();
    }
    s
}

fn same_up_to_phase(a: &StateVector, b: &StateVector) -> bool {
    (a.inner(b).norm() - 1.0).abs() < 1e-10
}

fn operands(g: GateKind) -> Vec<u32> {
    if g.arity() == 2 { vec![0, 1] } else { vec![1] }
}

fn reference(g: GateKind, p: &[f64]) -> StateVector {
    run(&[(g, p.to_vec(), operands(g))])
}

fn expand(steps: &[Step], ops: &[u32]) -> Vec<(GateKind, Vec<f64>, Vec<u32>)> {
    steps
        .iter()
        .map(|s| {
            (
                s.gate,
                s.params.clone(),
                s.operands.iter().map(|i| ops[*i]).collect(),
            )
        })
        .collect()
}

fn angles(g: GateKind) -> Vec<Vec<f64>> {
    if g.num_params() == 0 {
        vec![vec![]]
    } else {
        [
            0.0,
            0.37,
            -1.9,
            PI / 4.0,
            3.0 * PI / 4.0,
            -PI / 2.0,
            PI,
            7.0 * PI / 4.0,
        ]
        .iter()
        .map(|a| vec![*a])
        .collect()
    }
}

#[test]
fn every_rule_is_an_identity_up_to_phase() {
    for g in GateKind::ALL {
        for p in angles(g) {
            let want = reference(g, &p);
            for rule in rules(g, &p) {
                let got = run(&expand(&rule, &operands(g)));
                assert!(same_up_to_phase(&want, &got), "{g:?}({p:?}) rule {rule:?}");
            }
        }
    }
}

fn fabric(native: &str) -> Fabric {
    let p = parse(&format!(
        "qfhdl 0.1; fabric F {{ sites 2; connect 0 <-> 1; native {{ {native}, measure }}; }}"
    ));
    Fabric::all_from_file(&p.file).0.remove(0)
}

#[test]
fn realizations_are_correct_and_native() {
    for native in [
        "h, rz, cx",
        "rx, ry, cz",
        "rz, rx, cz",
        "h, s, t, cx",
        "x, y, z, h, s, t, rx, ry, rz, cx, cz, swap",
    ] {
        let f = fabric(native);
        let mut r = Realizer::new(&f);
        for g in GateKind::ALL {
            for p in angles(g) {
                // Clifford+T realizes only rotations by multiples of π/4.
                let Some(seq) = r.realize(g, &p) else {
                    assert_eq!(
                        native, "h, s, t, cx",
                        "{g:?}({p:?}) unrealizable on {{{native}}}"
                    );
                    continue;
                };
                assert!(
                    seq.iter().all(|s| f.supports_gate(s.gate)),
                    "{g:?} on {{{native}}}: {seq:?}"
                );
                let got = run(&expand(&seq, &operands(g)));
                assert!(
                    same_up_to_phase(&reference(g, &p), &got),
                    "{g:?}({p:?}) on {{{native}}}: {seq:?}"
                );
            }
        }
    }
}

#[test]
fn clifford_t_realizes_eighth_turns_only() {
    let f = fabric("h, s, t, cx");
    let mut r = Realizer::new(&f);
    assert!(r.realize(GateKind::Rz, &[3.0 * PI / 4.0]).is_some());
    assert!(r.realize(GateKind::Rz, &[0.37]).is_none());
}
