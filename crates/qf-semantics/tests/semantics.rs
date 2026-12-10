//! Static semantics on the manuscript examples (§5, §8.2) and on the
//! diagnostics of §6.2, end to end: source → elaboration → SSA → simulation.

use qf_ir::{Effect, GateKind, OpKind, Output, ssa};
use qf_semantics::{check, elaborate};
use qf_sim::{Engine, RunConfig};
use qf_syntax::parse;

const BELL: &str = "qfhdl 0.1;
module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}";

const RESET_BY_FEEDBACK: &str = "qfhdl 0.1;
module ResetByFeedback() -> bit {
    qubit q;
    h q;
    let m = measure q;
    if m == 1 { x q; }
    let result = measure q;
    discard q;
    return result;
}";

const ECHO: &str = "qfhdl 0.1;
unitary Prepare(inout qubit q) {
    h q;
    rz(pi/4) q;
}
module Echo() -> bit {
    qubit q;
    Prepare(q);
    adjoint Prepare(q);
    let result = measure q;
    discard q;
    return result;
}";

const GHZ: &str = "qfhdl 0.1;
module GHZ<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}";

const TELEPORT: &str = "qfhdl 0.1;
module Teleport(in qubit src) -> qubit {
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

fn codes(src: &str) -> Vec<String> {
    let p = parse(src);
    assert!(!p.has_errors(), "parse errors: {:?}", p.diagnostics);
    check(&p.file)
        .diagnostics
        .into_iter()
        .map(|d| d.code)
        .collect()
}

fn assert_clean(src: &str) {
    let c = codes(src);
    assert!(c.is_empty(), "unexpected diagnostics {c:?}");
}

fn assert_code(src: &str, code: &str) {
    let c = codes(src);
    assert!(c.iter().any(|x| x == code), "expected {code}, got {c:?}");
}

fn exact(src: &str, module: &str, args: &[u64]) -> Vec<(String, f64)> {
    let file = parse(src).file;
    let el = elaborate(&file, module, args).expect("elaborates");
    let run = Engine::run(&el.circuit, &RunConfig::default()).expect("runs");
    run.exact.expect("exact distribution").outcomes
}

fn prob(outcomes: &[(String, f64)], key: &str) -> f64 {
    outcomes
        .iter()
        .find(|(k, _)| k == key)
        .map_or(0.0, |(_, p)| *p)
}

// ── manuscript examples ─────────────────────────────────────────────────────

#[test]
fn manuscript_examples_are_well_typed() {
    for src in [BELL, RESET_BY_FEEDBACK, ECHO, GHZ, TELEPORT] {
        assert_clean(src);
    }
}

#[test]
fn bell_elaborates_with_ports_and_outputs_in_order() {
    let el = elaborate(&parse(BELL).file, "Bell", &[]).unwrap();
    assert_eq!(el.ports.get("ctrl"), Some(&0));
    assert_eq!(el.ports.get("target"), Some(&1));
    assert_eq!(el.circuit.output, Output::Bits(vec![0, 1]));
    assert!(el.effects.contains(Effect::Measure));
    let out = exact(BELL, "Bell", &[]);
    assert!((prob(&out, "00") - 0.5).abs() < 1e-12);
    assert!((prob(&out, "11") - 0.5).abs() < 1e-12);
}

#[test]
fn reset_by_feedback_always_yields_zero() {
    let el = elaborate(&parse(RESET_BY_FEEDBACK).file, "ResetByFeedback", &[]).unwrap();
    assert!(el.circuit.is_dynamic());
    assert!(el.effects.contains(Effect::ClassicalControlOrWait));
    assert!((prob(&exact(RESET_BY_FEEDBACK, "ResetByFeedback", &[]), "0") - 1.0).abs() < 1e-12);
}

#[test]
fn echo_inlines_the_adjoint_in_reverse_order() {
    let el = elaborate(&parse(ECHO).file, "Echo", &[]).unwrap();
    let gates: Vec<(GateKind, Vec<f64>)> = el
        .circuit
        .ops
        .iter()
        .filter_map(|o| match &o.kind {
            OpKind::Gate { gate, params, .. } => Some((*gate, params.clone())),
            _ => None,
        })
        .collect();
    let q = std::f64::consts::FRAC_PI_4;
    assert_eq!(
        gates,
        vec![
            (GateKind::H, vec![]),
            (GateKind::Rz, vec![q]),
            (GateKind::Rz, vec![-q]),
            (GateKind::H, vec![]),
        ]
    );
    assert!((prob(&exact(ECHO, "Echo", &[]), "0") - 1.0).abs() < 1e-12);
}

#[test]
fn ghz_is_elaborated_per_instance() {
    for n in 1..=5u64 {
        let el = elaborate(&parse(GHZ).file, "GHZ", &[n]).unwrap();
        assert_eq!(el.circuit.qubits.len(), n as usize);
        assert_eq!(el.ports.len(), n as usize);
        assert!(el.ports.contains_key(&format!("data[{}]", n - 1)));
        assert_eq!(
            el.circuit.count_gates(|g| g == GateKind::Cx),
            (n - 1) as usize
        );
        let out = exact(GHZ, "GHZ", &[n]);
        let zeros = "0".repeat(n as usize);
        let ones = "1".repeat(n as usize);
        assert!((prob(&out, &zeros) - 0.5).abs() < 1e-12);
        assert!((prob(&out, &ones) - 0.5).abs() < 1e-12);
    }
}

#[test]
fn teleport_lowers_to_verified_ssa() {
    let el = elaborate(&parse(TELEPORT).file, "Teleport", &[]).unwrap();
    assert!(el.circuit.qubits[0].input);
    assert_eq!(el.circuit.output, Output::Qubits(vec![2]));
    let f = ssa::lower(&el.circuit).expect("lowers");
    ssa::verify(&f).expect("linear SSA verifies");
    let printed = f.to_string();
    assert_eq!(ssa::parse(&printed).unwrap().to_string(), printed);
}

#[test]
fn every_example_lowers_to_verified_ssa() {
    for (src, m, args) in [
        (BELL, "Bell", vec![]),
        (RESET_BY_FEEDBACK, "ResetByFeedback", vec![]),
        (ECHO, "Echo", vec![]),
        (GHZ, "GHZ", vec![4]),
    ] {
        let el = elaborate(&parse(src).file, m, &args).unwrap();
        let f = ssa::lower(&el.circuit).unwrap();
        ssa::verify(&f).unwrap();
    }
}

#[test]
fn deploy_arguments_drive_checked_instances() {
    let src = format!(
        "{GHZ}\nfabric F {{ sites 3; connect 0 <-> 1; }}\ndeploy GHZ<3> on F {{ require qubits <= 3; }}"
    );
    let a = check(&parse(&src).file);
    assert!(!a.has_errors(), "{:?}", a.diagnostics);
    let ghz = a.callables.iter().find(|c| c.name == "GHZ").unwrap();
    assert_eq!(ghz.instances, vec![vec![3]]);
    assert!(ghz.ports.contains(&"data[2]".to_owned()));
}

#[test]
fn statement_effects_are_recorded_for_inlay_hints() {
    let p = parse(RESET_BY_FEEDBACK);
    let a = check(&p.file);
    let if_stmt = RESET_BY_FEEDBACK.find("if m").unwrap() as u32;
    let (_, eff) = a
        .facts
        .stmt_effects
        .iter()
        .find(|((s, _), _)| *s == if_stmt)
        .expect("effects of the `if`");
    assert!(eff.contains(Effect::ClassicalControlOrWait));
    assert!(eff.contains(Effect::Unitary));
}

// ── diagnostics of §6.2 ─────────────────────────────────────────────────────

#[test]
fn e1001_use_after_discard() {
    assert_code(
        "qfhdl 0.1; module M() { qubit q; discard q; h q; }",
        "E1001",
    );
}

#[test]
fn e1001_use_after_in_transfer() {
    assert_code(
        "qfhdl 0.1;
         module Sink(in qubit q) { discard q; }
         module M() { qubit q; Sink(q); h q; }",
        "E1001",
    );
}

#[test]
fn e1002_aliased_operands() {
    assert_code(
        "qfhdl 0.1; module M() { qubit q; cx q, q; discard q; }",
        "E1002",
    );
    assert_code(
        "qfhdl 0.1; module M() { qubit q[2]; cx q[1], q[1]; discard q; }",
        "E1002",
    );
}

#[test]
fn e1003_adjoint_of_module() {
    assert_code(
        "qfhdl 0.1;
         module P(inout qubit q) { h q; }
         module M() { qubit q; adjoint P(q); discard q; }",
        "E1003",
    );
}

#[test]
fn e1004_branches_disagree() {
    assert_code(
        "qfhdl 0.1;
         module M() { qubit q, r; let m = measure q; if m == 1 { discard r; } discard q; }",
        "E1004",
    );
}

#[test]
fn e1005_leaked_ancilla_has_a_fix() {
    let p = parse("qfhdl 0.1; module M() { qubit q; h q; }");
    let a = check(&p.file);
    let d = a
        .diagnostics
        .iter()
        .find(|d| d.code == "E1005")
        .expect("E1005");
    assert_eq!(d.suggestions[0].edits[0].text, "discard q;\n");
}

#[test]
fn e1006_parallel_overlap() {
    assert_code(
        "qfhdl 0.1; module M() { qubit a, b; parallel { h a; cx a, b; } discard a; discard b; }",
        "E1006",
    );
    assert_clean(
        "qfhdl 0.1; module M() { qubit a, b; parallel { h a; h b; } discard a; discard b; }",
    );
}

#[test]
fn e1008_index_out_of_bounds() {
    assert_code(
        "qfhdl 0.1; module M() { qubit q[2]; h q[2]; discard q; }",
        "E1008",
    );
}

#[test]
fn e1009_undefined_with_suggestion() {
    let p = parse("qfhdl 0.1; module M() { qubit anc; h ancc; discard anc; }");
    let a = check(&p.file);
    let d = a
        .diagnostics
        .iter()
        .find(|d| d.code == "E1009")
        .expect("E1009");
    assert_eq!(d.suggestions[0].edits[0].text, "anc");
}

#[test]
fn e1010_runtime_value_where_constant_required() {
    assert_code(
        "qfhdl 0.1; module M() { qubit q; let m = measure q; rz(m) q; discard q; }",
        "E1010",
    );
}

#[test]
fn e1012_missing_return() {
    assert_code(
        "qfhdl 0.1; module M() -> bit { qubit q; discard q; }",
        "E1012",
    );
}

#[test]
fn e1015_gate_arity() {
    assert_code(
        "qfhdl 0.1; module M() { qubit q; cx q; discard q; }",
        "E1015",
    );
    assert_code(
        "qfhdl 0.1; module M() { qubit q; rz q; discard q; }",
        "E1015",
    );
}

#[test]
fn e1017_duplicate_port() {
    assert_code(
        "qfhdl 0.1; module M() { qubit a @port(p), b @port(p); discard a; discard b; }",
        "E1017",
    );
}

#[test]
fn e1019_effects_forbidden_in_unitary() {
    for body in ["let m = measure q;", "discard q;", "reset q;", "qubit r;"] {
        assert_code(
            &format!("qfhdl 0.1; unitary U(inout qubit q) {{ {body} }}"),
            "E1019",
        );
    }
}

#[test]
fn e1007_recursion() {
    assert_code("qfhdl 0.1; unitary U(inout qubit q) { U(q); }", "E1007");
}

#[test]
fn diagnostics_do_not_cascade() {
    let c = codes("qfhdl 0.1; module M() { qubit q; discard q; h q; x q; }");
    assert_eq!(c.iter().filter(|x| *x == "E1001").count(), 2);
    assert!(!c.contains(&"E1005".to_owned()));
}
