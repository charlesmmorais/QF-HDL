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
/// (revision 6: calls to modules with a result).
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
    // Make every resource claim consistent with the corrupted circuit, so
    // that only the semantic check can object.
    plan.candidate.metrics.gates -= 1;
    let recount = verify(&s.logical, &plan, &f, &s.contract, &Limits::default())
        .report()
        .recomputed
        .clone();
    plan.candidate.metrics.depth = recount.depth;
    plan.candidate.metrics.qubits = recount.qubits;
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

const RATED: &str = "fabric RatedLine {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
    error h = 0.001; error x = 0.001; error z = 0.001; error cx = 0.01;
    error measure = 0.02; error reset = 0.001;
}";

/// `RatedLine` without a rate for `cx`, the noisiest operation of `Bell`.
const PARTLY_RATED: &str = "fabric PartlyRated {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
    error h = 0.001; error measure = 0.02;
}";

/// A change to the metrics a plan claims.
type Corruption = fn(&mut qf_compile::contract::Metrics);

fn status_of(o: &Outcome, name: &str) -> CheckStatus {
    o.report()
        .checks
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no check `{name}`"))
        .status
}

#[test]
fn every_contract_metric_is_recomputed_not_copied() {
    let (s, f) = synth(
        &[BELL, RATED, "deploy Bell on RatedLine { }"],
        &Options::default(),
    );
    assert!(check(&s, &f).is_verified());
    let recomputed = check(&s, &f).report().recomputed.clone();
    let claimed = &s.plan.as_ref().unwrap().candidate.metrics;
    assert_eq!(
        (recomputed.qubits, recomputed.depth, recomputed.risk),
        (claimed.qubits, claimed.depth, claimed.risk)
    );

    // A plan that understates any metric is refuted by the matching check,
    // whatever the compiler claims.
    let tamper: [(&str, Corruption); 3] = [
        ("occupancy", |m| m.qubits -= 1),
        ("depth", |m| m.depth -= 1),
        ("risk", |m| m.risk = m.risk.map(|r| r / 2.0)),
    ];
    for (name, corrupt) in tamper {
        let mut plan = s.plan.clone().unwrap();
        corrupt(&mut plan.candidate.metrics);
        let o = verify(&s.logical, &plan, &f, &s.contract, &Limits::default());
        assert_eq!(o.report().verdict, Verdict::Failed, "{name}");
        assert_eq!(status_of(&o, name), CheckStatus::Fail, "{name}");
    }
}

#[test]
fn contract_is_judged_on_recomputed_metrics() {
    // The claim says the plan is tiny; the recomputed occupancy violates the
    // requirement, so the verdict cannot be `verified`.
    let (s, f) = synth(
        &[
            BELL,
            RATED,
            "deploy Bell on RatedLine { require qubits <= 2; }",
        ],
        &Options::default(),
    );
    assert!(check(&s, &f).is_verified());
    let mut plan = s.plan.clone().unwrap();
    plan.circuit.ops.insert(0, Op::gate(GateKind::X, vec![2]));
    plan.circuit.ops.insert(1, Op::gate(GateKind::X, vec![2]));
    let o = verify(&s.logical, &plan, &f, &s.contract, &Limits::default());
    assert_eq!(o.report().recomputed.qubits, 3);
    assert_eq!(o.report().verdict, Verdict::Failed);
    assert_eq!(status_of(&o, "require qubits <= 2"), CheckStatus::Fail);
}

#[test]
fn risk_with_a_missing_rate_is_unknown_and_inconclusive() {
    let (s, f) = synth(
        &[
            BELL,
            PARTLY_RATED,
            "deploy Bell on PartlyRated { require risk <= 0.5; }",
        ],
        &Options::default(),
    );
    let claimed = &s.plan.as_ref().unwrap().candidate.metrics;
    assert_eq!(
        claimed.risk, None,
        "cx has no rate: risk must not be partial"
    );
    let o = check(&s, &f);
    assert_eq!(o.report().recomputed.risk, None);
    assert_eq!(status_of(&o, "risk"), CheckStatus::Pass);
    assert_eq!(status_of(&o, "require risk <= 0.5"), CheckStatus::Undecided);
    assert_eq!(o.report().verdict, Verdict::Inconclusive);

    let (s, f) = synth(
        &[
            BELL,
            RATED,
            "deploy Bell on RatedLine { require risk <= 0.5; }",
        ],
        &Options::default(),
    );
    assert!(check(&s, &f).is_verified());
}

#[test]
fn routing_swaps_are_undecided_by_the_verifier() {
    let (s, f) = synth(
        &[
            BELL,
            TINY,
            "deploy Bell on TinyLine { require swaps <= 5; }",
        ],
        &Options::default(),
    );
    assert_eq!(
        s.plan.as_ref().unwrap().candidate.metrics.swaps,
        Some(0),
        "the compiler knows its own count"
    );
    let o = check(&s, &f);
    assert_eq!(status_of(&o, "require swaps <= 5"), CheckStatus::Undecided);
    assert_eq!(o.report().verdict, Verdict::Inconclusive);
}

#[test]
fn equivalence_is_described_as_numerical() {
    let (s, f) = synth(
        &[BELL, TINY, "deploy Bell on TinyLine { }"],
        &Options::default(),
    );
    let r = check(&s, &f).report().clone();
    assert!(r.method.contains("numerical equivalence check"));
    assert!(!r.method.contains("exact"));
    assert!(r.assumptions.iter().any(|a| a.contains("tolerance 1e-9")));
}
