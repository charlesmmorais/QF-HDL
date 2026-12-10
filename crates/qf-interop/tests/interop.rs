//! OpenQASM interop end to end: every translation is checked by running the
//! QF-HDL front end on generated source and comparing exact distributions.

use qf_interop::{ExportOptions, Level, from_openqasm, to_openqasm3, to_qfhdl_source};
use qf_ir::Circuit;
use qf_semantics::{check, elaborate};
use qf_sim::{Engine, RunConfig};
use qf_syntax::parse;

fn exact(c: &Circuit) -> Vec<(String, f64)> {
    let r = Engine::run(
        c,
        &RunConfig {
            shots: 16,
            ..RunConfig::default()
        },
    )
    .unwrap();
    let mut v = r.exact.expect("exact distribution").outcomes;
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn same(a: &[(String, f64)], b: &[(String, f64)]) {
    let key = |v: &[(String, f64)]| {
        v.iter()
            .filter(|(_, p)| *p > 1e-12)
            .map(|(k, p)| (k.clone(), (p * 1e9).round()))
            .collect::<Vec<_>>()
    };
    assert_eq!(key(a), key(b));
}

/// OpenQASM → QF-HDL source → front end must accept it → same distribution.
fn through_qfhdl(qasm: &str, module: &str) -> String {
    let imp = from_openqasm(qasm, module).unwrap();
    let t = to_qfhdl_source(&imp).unwrap();
    let parsed = parse(&t.text);
    assert!(!parsed.has_errors(), "{}\n{:?}", t.text, parsed.diagnostics);
    let diags = check(&parsed.file).diagnostics;
    assert!(diags.is_empty(), "{}\n{diags:?}", t.text);
    let el = elaborate(&parsed.file, &imp.circuit.name, &[]).unwrap();
    same(&exact(&imp.circuit), &exact(&el.circuit));
    t.text
}

const BELL3: &str = r#"OPENQASM 3.0;
include "stdgates.inc";
qubit[2] q;
bit[2] c;
h q[0];
cx q[0], q[1];
c = measure q;
"#;

#[test]
fn bell_openqasm3_to_qfhdl() {
    let src = through_qfhdl(BELL3, "Bell");
    assert!(src.contains("module Bell() -> bit[2] {"), "{src}");
    assert!(src.contains("let c0 = measure q[0];"), "{src}");
    assert!(src.contains("discard q;"), "{src}");
    assert!(src.contains("return [c0, c1];"), "{src}");
}

#[test]
fn teleport_with_feedback() {
    let qasm = r#"OPENQASM 3.0;
include "stdgates.inc";
qubit[3] q;
bit[3] c;
ry(0.7) q[0];
h q[1];
cx q[1], q[2];
cx q[0], q[1];
h q[0];
c[0] = measure q[0];
c[1] = measure q[1];
if (c[1] == 1) { x q[2]; }
if (c[0]) z q[2];
c[2] = measure q[2];
"#;
    through_qfhdl(qasm, "Teleport");
    // The teleported qubit c[2] carries the prepared state: P(1) = sin²(0.35),
    // independently of the two correction bits.
    let imp = from_openqasm(qasm, "Teleport").unwrap();
    let d = exact(&imp.circuit);
    let p1: f64 = d
        .iter()
        .filter(|(k, _)| k.as_bytes()[2] == b'1')
        .map(|(_, p)| p)
        .sum();
    assert!((p1 - 0.35f64.sin().powi(2)).abs() < 1e-12, "{d:?}");
    for m in ["00", "01", "10", "11"] {
        let pm: f64 = d
            .iter()
            .filter(|(k, _)| k.starts_with(m))
            .map(|(_, p)| p)
            .sum();
        assert!((pm - 0.25).abs() < 1e-12, "{d:?}");
    }
}

#[test]
fn openqasm2_with_qelib_registers_and_conditions() {
    let qasm = r#"OPENQASM 2.0;
include "qelib1.inc";
qreg q[2];
creg c[2];
u3(pi/2, 0, pi) q[0];
cu1(pi/2) q[0], q[1];
measure q -> c;
if (c == 1) x q[1];
measure q[1] -> c[1];
"#;
    let src = through_qfhdl(qasm, "Legacy");
    // c[1] is measured twice: the second binding gets a fresh name.
    assert!(src.contains("let c1_1 = measure q[1];"), "{src}");
    assert!(src.contains("c0 == 1 && c1 == 0"), "{src}");
}

#[test]
fn user_gates_inverse_and_broadcast() {
    let qasm = r#"OPENQASM 3.0;
include "stdgates.inc";
gate prep(theta) a, b { ry(theta) a; cx a, b; rz(theta / 2) b; }
qubit[2] q;
qubit r;
bit[3] c;
prep(0.9) q[0], q[1];
inv @ prep(0.9) q[0], q[1];
h q;
cx q[0], r;
c[0] = measure q[0];
c[1] = measure q[1];
c[2] = measure r;
"#;
    through_qfhdl(qasm, "Gates");
    let imp = from_openqasm(qasm, "Gates").unwrap();
    // prep · prep† = I, so the state is H⊗H|00⟩ followed by a CX copy.
    let d = exact(&imp.circuit);
    assert_eq!(d.len(), 4);
    assert!(d.iter().all(|(_, p)| (p - 0.25).abs() < 1e-12));
}

#[test]
fn harmless_constructs_are_reported_not_hidden() {
    let qasm = "OPENQASM 3.0;\ninclude \"stdgates.inc\";\nqubit[2] q;\nbit[2] c;\nh q[0];\nbarrier q;\nsx q[1];\nc = measure q;\n";
    let imp = from_openqasm(qasm, "R").unwrap();
    let lines: Vec<(Level, Option<u32>)> = imp
        .report
        .entries
        .iter()
        .map(|e| (e.level, e.line))
        .collect();
    assert!(lines.contains(&(Level::Info, Some(6))), "{:?}", imp.report);
    assert!(lines.contains(&(Level::Info, Some(7))), "{:?}", imp.report);
    assert!(imp.report.is_lossless());
}

#[test]
fn unsupported_constructs_fail_with_location_and_hint() {
    let cases = [
        (
            "OPENQASM 3.0;\nqubit q;\nfor int i in [0:3] { x q; }\n",
            3,
            "loops",
        ),
        (
            "OPENQASM 3.0;\nqubit[2] q;\nctrl @ x q[0], q[1];\n",
            3,
            "modifier",
        ),
        (
            "OPENQASM 3.0;\ninclude \"mylib.inc\";\n",
            2,
            "cannot include",
        ),
        ("OPENQASM 3.0;\nqubit q;\nfoo q;\n", 3, "unknown gate"),
        (
            "OPENQASM 3.0;\nqubit[2] a;\nqubit[3] b;\ncx a, b;\n",
            4,
            "broadcast",
        ),
        ("OPENQASM 3.0;\nqubit q;\ncx q, q;\n", 3, "same qubit"),
        ("OPENQASM 3.0;\nqubit[2] q;\nx q[2];\n", 3, "out of range"),
        ("OPENQASM 3.0;\nqubit q;\ndelay[100ns] q;\n", 3, "timing"),
        (
            "OPENQASM 3.0;\ngate g a { g a; }\nqubit q;\ng q;\n",
            2,
            "recursively",
        ),
    ];
    for (src, line, needle) in cases {
        let e = from_openqasm(src, "E").unwrap_err();
        assert_eq!(e.line, Some(line), "{src}: {e}");
        assert!(e.message.contains(needle), "{src}: {e}");
    }
    let e = from_openqasm(
        "OPENQASM 3.0;\nqubit q;\nfor int i in [0:3] { x q; }\n",
        "E",
    )
    .unwrap_err();
    assert!(e.hint.is_some());
}

#[test]
fn measurement_inside_if_is_rejected_by_the_qfhdl_writer() {
    let qasm = "OPENQASM 3.0;\nqubit[2] q;\nbit[2] c;\nc[0] = measure q[0];\nif (c[0]) { c[1] = measure q[1]; }\n";
    let imp = from_openqasm(qasm, "M").unwrap();
    assert!(
        to_qfhdl_source(&imp)
            .unwrap_err()
            .message
            .contains("inside `if`")
    );
}

const QFHDL_TELEPORT: &str = "qfhdl 0.1;
module Teleport() -> bit[3] {
    qubit src, a, b;
    ry(0.7) src;
    h a; cx a, b;
    cx src, a; h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    let out = measure b;
    discard src;
    discard a;
    discard b;
    return [mz, mx, out];
}";

#[test]
fn qfhdl_to_openqasm3_round_trips() {
    {
        let (src, module) = (QFHDL_TELEPORT, "Teleport");
        let p = parse(src);
        let el = elaborate(&p.file, module, &[]).unwrap();
        let t = to_openqasm3(
            &el.circuit,
            &ExportOptions {
                reset_allocated: true,
                declare_outputs: false,
            },
        )
        .unwrap();
        assert!(
            t.text
                .starts_with("OPENQASM 3.0;\ninclude \"stdgates.inc\";\n"),
            "{}",
            t.text
        );
        assert!(t.text.contains("ry(0.7) q[0];"), "{}", t.text);
        assert!(t.text.contains("if (c[1] == 1) {"), "{}", t.text);
        let back = from_openqasm(&t.text, module).unwrap();
        same(&exact(&el.circuit), &exact(&back.circuit));
    }
}

#[test]
fn ghz_export_round_trip_and_exact_angles() {
    let src = "qfhdl 0.1;
module G<const N: uint>() -> bit[N] {
    qubit q[N];
    h q[0];
    rz(3*pi/4) q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}";
    let p = parse(src);
    let el = elaborate(&p.file, "G", &[4]).unwrap();
    let t = to_openqasm3(&el.circuit, &ExportOptions::default()).unwrap();
    assert!(t.text.contains("rz(3*pi/4) q[0];"), "{}", t.text);
    let back = from_openqasm(&t.text, "G").unwrap();
    same(&exact(&el.circuit), &exact(&back.circuit));
}

#[test]
fn returned_qubits_are_a_stated_loss() {
    let src = "qfhdl 0.1;
module Keep() -> qubit {
    qubit a;
    h a;
    return a;
}";
    let p = parse(src);
    let el = elaborate(&p.file, "Keep", &[]).unwrap();
    let t = to_openqasm3(&el.circuit, &ExportOptions::default()).unwrap();
    assert!(!t.report.is_lossless());
}
