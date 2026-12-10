//! The verifier accepts every plan the engine produces for the manuscript
//! examples, and rejects deliberately corrupted plans — including a corruption
//! that output distributions alone would not reveal.

use qf_compile::{Options, Policy, Synthesis, compile_deploy};
use qf_fabric::Fabric;
use qf_ir::{GateKind, Op, OpKind};
use qf_syntax::ast::Decl;
use qf_syntax::parse;
use qf_verify::{CheckStatus, Limits, Outcome, Verdict, verify};

const BELL: &str = "module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}";

const TELEPORT: &str = "module Teleport(in qubit src) -> qubit {
    qubit a, b;
    h a; cx a, b;
    cx src, a; h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    discard src;
    discard a;
    return b;
}";

const TINY: &str = "fabric TinyLine {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
}";

const ADAPTIVE: &str = "fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1; connect 1 <-> 2; connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns; duration x = 50ns; duration z = 50ns;
    duration cx = 100ns; duration measure = 800ns; duration configure = 300ns;
}";

fn synth(parts: &[&str], opts: &Options) -> (Synthesis, Fabric) {
    let src = format!("qfhdl 0.1;\n{}", parts.join("\n"));
    let p = parse(&src);
    assert!(!p.has_errors(), "{:?}", p.diagnostics);
    let (fabrics, _) = Fabric::all_from_file(&p.file);
    let deploy = p
        .file
        .decls
        .iter()
        .find_map(|d| {
            if let Decl::Deploy(d) = d {
                Some(d)
            } else {
                None
            }
        })
        .unwrap();
    let s = compile_deploy(&p.file, &src, deploy, &fabrics, opts).expect("compiles");
    let f = fabrics
        .into_iter()
        .find(|f| f.name == deploy.fabric.name)
        .unwrap();
    (s, f)
}

fn check(s: &Synthesis, f: &Fabric) -> Outcome {
    verify(
        &s.logical,
        s.plan.as_ref().expect("plan"),
        f,
        &s.contract,
        &Limits::default(),
    )
}

fn failed_check(o: &Outcome) -> String {
    o.report()
        .checks
        .iter()
        .find(|c| c.status == CheckStatus::Fail)
        .map(|c| c.name.clone())
        .unwrap_or_default()
}

#[test]
fn every_policy_on_adaptive_line_verifies() {
    let deploy =
        "deploy Bell on AdaptiveLine { place ctrl at 0; place target at 3; require qubits <= 4; }";
    let fabric = Fabric::all_from_file(&parse(&format!("qfhdl 0.1; {ADAPTIVE}")).file)
        .0
        .remove(0);
    for policy in Policy::all_for(&fabric) {
        let (s, f) = synth(
            &[BELL, ADAPTIVE, deploy],
            &Options {
                policies: Some(vec![policy]),
                ..Options::default()
            },
        );
        let o = check(&s, &f);
        assert!(o.is_verified(), "{policy:?}: {:#?}", o.report().checks);
    }
}

#[test]
fn teleport_preserves_entanglement_with_a_reference() {
    let (s, f) = synth(
        &[TELEPORT, TINY, "deploy Teleport on TinyLine { }"],
        &Options::default(),
    );
    let o = check(&s, &f);
    assert!(o.is_verified(), "{:#?}", o.report().checks);
    let eq = o
        .report()
        .checks
        .iter()
        .find(|c| c.name == "instrument equivalence")
        .unwrap();
    assert!(eq.detail.contains("1 reference"), "{}", eq.detail);
}

/// A module that calls `Teleport` and binds its result is inlined before
/// synthesis; the plan of the caller verifies against the same reference
/// (revision 5: calls to modules with a result).
#[test]
fn caller_of_teleport_verifies_through_the_inlined_call() {
    let relay = "module Relay(in qubit msg) -> qubit {
        let far = Teleport(msg);
        return far;
    }";
    let (s, f) = synth(
        &[TELEPORT, relay, TINY, "deploy Relay on TinyLine { }"],
        &Options::default(),
    );
    let o = check(&s, &f);
    assert!(o.is_verified(), "{:#?}", o.report().checks);
    let eq = o
        .report()
        .checks
        .iter()
        .find(|c| c.name == "instrument equivalence")
        .unwrap();
    assert!(eq.detail.contains("1 reference"), "{}", eq.detail);
}

/// Remove the conditional Z correction of teleportation. Every measurement
/// distribution is unchanged, but the output qubit is wrong for |+⟩-like
/// inputs; the Choi check catches it.
#[test]
fn missing_correction_is_caught_although_distributions_agree() {
    let (s, f) = synth(
        &[TELEPORT, TINY, "deploy Teleport on TinyLine { }"],
        &Options::default(),
    );
    let mut plan = s.plan.clone().unwrap();
    let before = plan.circuit.ops.len();
    plan.circuit.ops.retain(|op| match &op.kind {
        OpKind::If { then_ops, .. } => !then_ops.iter().any(|o| {
            matches!(
                o.kind,
                OpKind::Gate {
                    gate: GateKind::Z,
                    ..
                }
            )
        }),
        _ => true,
    });
    assert_eq!(plan.circuit.ops.len(), before - 1);
    plan.candidate.metrics.gates -= 1;
    let o = verify(&s.logical, &plan, &f, &s.contract, &Limits::default());
    assert_eq!(o.report().verdict, Verdict::Failed);
    assert_eq!(failed_check(&o), "instrument equivalence");
}

#[test]
fn wrong_gate_is_caught() {
    let (s, f) = synth(
        &[BELL, TINY, "deploy Bell on TinyLine { }"],
        &Options::default(),
    );
    let mut plan = s.plan.clone().unwrap();
    for op in &mut plan.circuit.ops {
        if let OpKind::Gate {
            gate: g @ GateKind::H,
            ..
        } = &mut op.kind
        {
            *g = GateKind::X;
        }
    }
    assert_eq!(
        failed_check(&verify(
            &s.logical,
            &plan,
            &f,
            &s.contract,
            &Limits::default()
        )),
        "instrument equivalence"
    );
}

#[test]
fn non_adjacent_interaction_is_caught() {
    let (s, f) = synth(
        &[
            BELL,
            TINY,
            "deploy Bell on TinyLine { place ctrl at 0; place target at 1; }",
        ],
        &Options::default(),
    );
    let mut plan = s.plan.clone().unwrap();
    for op in &mut plan.circuit.ops {
        if let OpKind::Gate {
            gate: GateKind::Cx,
            qubits,
            ..
        } = &mut op.kind
        {
            *qubits = vec![0, 2];
        }
    }
    assert_eq!(
        failed_check(&verify(
            &s.logical,
            &plan,
            &f,
            &s.contract,
            &Limits::default()
        )),
        "connectivity"
    );
}

#[test]
fn inflated_claims_and_ignored_placement_are_caught() {
    let (s, f) = synth(
        &[
            BELL,
            TINY,
            "deploy Bell on TinyLine { place ctrl at 0; place target at 1; }",
        ],
        &Options::default(),
    );
    let mut plan = s.plan.clone().unwrap();
    plan.candidate.metrics.two_qubit_gates = 0;
    assert_eq!(
        failed_check(&verify(
            &s.logical,
            &plan,
            &f,
            &s.contract,
            &Limits::default()
        )),
        "gate counts"
    );

    let mut plan = s.plan.clone().unwrap();
    plan.initial_map.insert("a".into(), 2);
    plan.final_map.insert("a".into(), 2);
    plan.initial_map.insert("b".into(), 1);
    let o = verify(&s.logical, &plan, &f, &s.contract, &Limits::default());
    assert_eq!(o.report().verdict, Verdict::Failed);
    assert!(
        o.report()
            .checks
            .iter()
            .any(|c| c.name == "placement" && c.status == CheckStatus::Fail)
    );
}

#[test]
fn injected_non_native_gate_is_caught() {
    let (s, f) = synth(
        &[BELL, TINY, "deploy Bell on TinyLine { }"],
        &Options::default(),
    );
    let mut plan = s.plan.clone().unwrap();
    plan.circuit
        .ops
        .insert(0, Op::gate_p(GateKind::Rz, vec![0.0], vec![0]));
    assert_eq!(
        failed_check(&verify(
            &s.logical,
            &plan,
            &f,
            &s.contract,
            &Limits::default()
        )),
        "native operations"
    );
}

#[test]
fn undecidable_contract_is_inconclusive_not_verified() {
    let (s, f) = synth(
        &[
            BELL,
            TINY,
            "deploy Bell on TinyLine { require latency <= 2us; }",
        ],
        &Options::default(),
    );
    let o = check(&s, &f);
    assert!(!o.is_verified());
    assert_eq!(o.report().verdict, Verdict::Inconclusive);
}

#[test]
fn size_limit_is_reported_as_undecided() {
    let (s, f) = synth(
        &[BELL, TINY, "deploy Bell on TinyLine { }"],
        &Options::default(),
    );
    let limits = Limits {
        max_qubits: 2,
        ..Limits::default()
    };
    let o = verify(
        &s.logical,
        s.plan.as_ref().unwrap(),
        &f,
        &s.contract,
        &limits,
    );
    assert_eq!(o.report().verdict, Verdict::Inconclusive);
}

#[test]
fn report_serializes() {
    let (s, f) = synth(
        &[BELL, TINY, "deploy Bell on TinyLine { }"],
        &Options::default(),
    );
    let v = serde_json::to_value(check(&s, &f).report()).unwrap();
    assert_eq!(v["schema"], "qf.verify.v1");
    assert_eq!(v["verdict"], "verified");
}
