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

// ── call results and generic instantiation (revision 6) ─────────────────────

/// Teleports ry(0.7)|0⟩ through the §8.2 module and measures the result.
fn teleport_caller(body: &str) -> String {
    format!(
        "{TELEPORT}
module Main() -> bit {{
    qubit src;
    ry(0.7) src;
{body}
}}"
    )
}

fn diagnostic(src: &str, code: &str) -> qf_syntax::diag::Diagnostic {
    let p = parse(src);
    assert!(!p.has_errors(), "parse errors: {:?}", p.diagnostics);
    check(&p.file)
        .diagnostics
        .into_iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("expected {code}"))
}

/// Probability of measuring 1 on ry(0.7)|0⟩: sin²(0.35).
const SIN2: f64 = 0.117_578_906_357_755_78;

#[test]
fn teleport_result_is_bound_and_used() {
    let src = teleport_caller(
        "    let far = Teleport(src);
    let result = measure far;
    discard far;
    return result;",
    );
    assert_clean(&src);
    let el = elaborate(&parse(&src).file, "Main", &[]).unwrap();
    // The callee's qubits are inlined with a prefix; no qubit is an input.
    assert!(el.circuit.qubits.iter().any(|q| q.name == "Teleport.b"));
    assert!(el.circuit.qubits.iter().all(|q| !q.input));
    ssa::verify(&ssa::lower(&el.circuit).unwrap()).expect("linear SSA verifies");
    assert!((prob(&exact(&src, "Main", &[]), "1") - SIN2).abs() < 1e-12);
}

#[test]
fn call_results_chain() {
    let src = teleport_caller(
        "    let hop = Teleport(src);
    let far = Teleport(hop);
    let result = measure far;
    discard far;
    return result;",
    );
    assert_clean(&src);
    assert!((prob(&exact(&src, "Main", &[]), "1") - SIN2).abs() < 1e-12);
}

#[test]
fn bit_and_array_results_are_bound() {
    let src = "qfhdl 0.1;
module Pair() -> qubit[2] {
    qubit a, b;
    h a;
    cx a, b;
    return [a, b];
}
module Bell() -> bit[2] {
    let p = Pair();
    let m = measure p;
    discard p;
    return m;
}
module Twice() -> bit[2] {
    let m = Bell();
    return m;
}";
    assert_clean(src);
    for module in ["Bell", "Twice"] {
        let out = exact(src, module, &[]);
        assert!((prob(&out, "00") - 0.5).abs() < 1e-12, "{module}");
        assert!((prob(&out, "11") - 0.5).abs() < 1e-12, "{module}");
    }
}

#[test]
fn generic_calls_instantiate_the_callee() {
    let src = "qfhdl 0.1;
module Spread<const N: uint>(inout qubit[N] q) {
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
}
module Ghz<const N: uint>() -> bit[N] {
    qubit q[N];
    Spread<N>(q);
    let m = measure q;
    discard q;
    return m;
}
module Three() -> bit[3] {
    let m = Ghz<3>();
    return m;
}";
    assert_clean(src);
    let out = exact(src, "Three", &[]);
    assert!((prob(&out, "000") - 0.5).abs() < 1e-12);
    assert!((prob(&out, "111") - 0.5).abs() < 1e-12);
    // The outer generic is threaded through by name.
    let el = elaborate(&parse(src).file, "Ghz", &[5]).unwrap();
    assert_eq!(el.circuit.count_gates(|g| g == GateKind::Cx), 4);
}

#[test]
fn generic_parameter_sizes_use_the_call_arguments() {
    let callee = "qfhdl 0.1; module G<const N: uint>(inout qubit[N] r) { h r; }";
    assert_clean(&format!(
        "{callee} module M() {{ qubit q[2]; G<2>(q); discard q; }}"
    ));
    assert_code(
        &format!("{callee} module M() {{ qubit q[2]; G<3>(q); discard q; }}"),
        "E1014",
    );
}

#[test]
fn in_arguments_pass_through_to_the_result() {
    let id = "qfhdl 0.1; module Id(in qubit a) -> qubit { return a; }";
    assert_clean(&format!(
        "{id} module M() {{ qubit p; let q = Id(p); h q; discard q; }}"
    ));
    // Inputs of the top-level module keep their own post-conditions.
    assert_clean(&format!(
        "{id} module M(in qubit src) -> qubit {{ let out = Id(src); return out; }}"
    ));
    assert_code(
        &format!("{id} module M(in qubit src) {{ let out = Id(src); }}"),
        "E1005",
    );
}

#[test]
fn e1001_consumed_argument_after_call() {
    let d = diagnostic(
        &teleport_caller(
            "    let far = Teleport(src);
    h src;
    let result = measure far;
    discard far;
    return result;",
        ),
        "E1001",
    );
    assert!(d.message.contains("src"), "{}", d.message);
}

#[test]
fn e1001_old_name_of_a_passed_through_qubit() {
    let d = diagnostic(
        "qfhdl 0.1;
         module Id(in qubit a) -> qubit { return a; }
         module M() { qubit p; let q = Id(p); h p; discard q; }",
        "E1001",
    );
    assert_eq!(d.message, "use of `p` after it was transferred with `in`");
}

#[test]
fn e1005_bound_result_never_released() {
    let d = diagnostic(
        &teleport_caller(
            "    let far = Teleport(src);
    let result = measure far;
    return result;",
        ),
        "E1005",
    );
    assert_eq!(d.message, "qubit `far` is never released");
    assert_eq!(d.suggestions[0].edits[0].text, "discard far;\n");
}

#[test]
fn e1005_qubit_result_dropped_by_a_statement_call() {
    let d = diagnostic(
        &teleport_caller(
            "    Teleport(src);
    qubit fresh;
    let result = measure fresh;
    discard fresh;
    return result;",
        ),
        "E1005",
    );
    assert!(
        d.message.contains("returned by `Teleport`"),
        "{}",
        d.message
    );
    // Classical results may be ignored.
    assert_clean(
        "qfhdl 0.1;
         module Coin() -> bit { qubit q; h q; let m = measure q; discard q; return m; }
         module M() { Coin(); }",
    );
}

#[test]
fn e1014_binding_a_call_without_result() {
    assert_code(
        "qfhdl 0.1;
         unitary U(inout qubit q) { h q; }
         module M() { qubit q; let r = U(q); discard q; }",
        "E1014",
    );
    assert_code(
        "qfhdl 0.1;
         module P(inout qubit q) { h q; }
         module M() { qubit q; let r = P(q); discard q; }",
        "E1014",
    );
}

#[test]
fn e1015_generic_argument_count() {
    let d = diagnostic(
        &format!("{GHZ} module M() -> bit[2] {{ let m = GHZ(); return m; }}"),
        "E1015",
    );
    assert!(
        d.notes.iter().any(|n| n.contains("GHZ<N>(…)")),
        "{:?}",
        d.notes
    );
    assert_code(
        "qfhdl 0.1;
         unitary U(inout qubit q) { h q; }
         module M() { qubit q; U<1>(q); discard q; }",
        "E1015",
    );
}

#[test]
fn e1010_generic_argument_must_be_constant() {
    assert_code(
        &format!("{GHZ} module M() {{ qubit q; let m = measure q; let r = GHZ<m>(); discard q; }}"),
        "E1010",
    );
}

#[test]
fn calls_are_no_longer_e1018() {
    let c = codes(&teleport_caller(
        "    let far = Teleport(src);
    let result = measure far;
    discard far;
    return result;",
    ));
    assert!(!c.contains(&"E1018".to_owned()), "{c:?}");
}

#[test]
fn branches_may_allocate_their_own_qubits() {
    // Regression: allocating in both branches of a measured `if` used to
    // index the linear state out of bounds.
    assert_clean(
        "qfhdl 0.1; module M() {
            qubit c; h c; let m = measure c;
            if m == 1 { qubit r; discard r; } else { qubit r2; x r2; discard r2; }
            discard c;
        }",
    );
    assert_code(
        "qfhdl 0.1; module M() {
            qubit c; h c; let m = measure c;
            if m == 1 { qubit r; } else { }
            discard c;
        }",
        "E1005",
    );
}

#[test]
fn a_pass_through_in_one_branch_does_not_leak_into_the_other() {
    let id = "qfhdl 0.1; module Id(in qubit a) -> qubit { return a; }";
    assert_clean(&format!(
        "{id} module M() {{
            qubit p, c; h c; let m = measure c;
            if m == 1 {{ let q = Id(p); discard q; }} else {{ discard p; }}
            discard c;
        }}"
    ));
    // After the join, the old name stays superseded.
    assert_code(
        &format!(
            "{id} module M() {{
                qubit p, c; h c; let m = measure c;
                if m == 1 {{ let q = Id(p); discard q; }} else {{ discard p; }}
                h p;
                discard c;
            }}"
        ),
        "E1001",
    );
}

// ── deployment targets ──────────────────────────────────────────────────────

const DEPLOY_PRELUDE: &str = "qfhdl 0.1;
fabric Line { sites 3; connect 0 <-> 1; connect 1 <-> 2; native { h, cx, measure }; }
module Ghz<const N: uint>() -> bit[N] {
    qubit q[N];
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let m = measure q;
    discard q;
    return m;
}
unitary Flip(inout qubit a) { h a; }
";

/// Diagnostics of `check` on the prelude plus one deployment, as (code, message).
fn deploy_diagnostics(deploy: &str) -> Vec<(String, String)> {
    let src = format!("{DEPLOY_PRELUDE}{deploy}\n");
    let p = parse(&src);
    assert!(!p.has_errors(), "parse errors: {:?}", p.diagnostics);
    check(&p.file)
        .diagnostics
        .into_iter()
        .map(|d| (d.code, d.message))
        .collect()
}

#[test]
fn check_resolves_deployment_targets_like_build() {
    // Before, `check` accepted all of these and only `qf build` reported them.
    for (deploy, message) in [
        ("deploy Nope on Line { }", "module `Nope` is not declared"),
        (
            "deploy Ghz<3> on Nowhere { }",
            "fabric `Nowhere` is not declared",
        ),
        (
            "deploy Ghz on Line { }",
            "`Ghz` expects 1 generic argument(s), found 0",
        ),
        (
            "deploy Ghz<3, 4> on Line { }",
            "`Ghz` expects 1 generic argument(s), found 2",
        ),
        ("deploy Flip on Line { }", "module `Flip` is not declared"),
    ] {
        let got = deploy_diagnostics(deploy);
        assert_eq!(
            got,
            vec![("E4005".to_string(), message.to_string())],
            "{deploy}"
        );
    }
}

#[test]
fn unknown_module_and_fabric_are_both_reported() {
    let got = deploy_diagnostics("deploy Nope on Nowhere { }");
    let codes: Vec<&str> = got.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(codes, ["E4005", "E4005"], "{got:?}");
}

#[test]
fn a_deployment_of_a_unitary_explains_why() {
    let src = format!("{DEPLOY_PRELUDE}deploy Flip on Line {{ }}\n");
    let d = check(&parse(&src).file)
        .diagnostics
        .into_iter()
        .find(|d| d.code == "E4005")
        .expect("E4005");
    assert!(
        d.notes.iter().any(|n| n.contains("`Flip` is a `unitary`")),
        "{:?}",
        d.notes
    );
}

#[test]
fn valid_deployments_stay_clean() {
    assert_clean(&format!("{DEPLOY_PRELUDE}deploy Ghz<3> on Line {{ }}\n"));
    assert_clean(&format!(
        "{DEPLOY_PRELUDE}deploy Ghz<2> on Line {{ }}\ndeploy Ghz<3> on Line {{ }}\n"
    ));
}

#[test]
fn e1020_elaboration_is_bounded() {
    let huge = [
        // An empty loop still costs one step per iteration.
        "qfhdl 0.1; module M() { for i in 0..1000000000000 { } }",
        // Nested loops multiply.
        "qfhdl 0.1; module M() { qubit q; for i in 0..100000 { for j in 0..100000 { x q; } } discard q; }",
        // One statement on a large register emits many operations; calls inline.
        "qfhdl 0.1; unitary U(inout qubit[4096] r) { h r; }
         module M() { qubit r[4096]; for i in 0..1000 { U(r); } discard r; }",
    ];
    for src in huge {
        // Terminates: the budget stops it after about a million steps.
        let c = codes(src);
        assert_eq!(
            c.iter().filter(|x| *x == "E1020").count(),
            1,
            "{src}: {c:?}"
        );
    }
    // Large but bounded programs are untouched.
    assert!(
        codes("qfhdl 0.1; module M() { qubit q; for i in 0..10000 { x q; } discard q; }")
            .is_empty()
    );
}
