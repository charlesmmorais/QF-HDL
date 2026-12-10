//! The facade end to end: check, build with independent verification, sealed
//! and reproducible QFC, interop, oracle and error shapes.

use qf_api::{
    ApiError, BuildOptions, Document, ExportOptions, ExportTarget, RunConfig, explain,
    import_openqasm, open_qfc, oracle_line_cx,
};

const SOURCE: &str = "qfhdl 0.1;
module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
}

deploy Bell on AdaptiveLine {
    place ctrl at 0;
    place target at 3;
    require qubits <= 4;
    require latency <= 2us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
";

fn doc() -> Document {
    Document::new("bell.qf", SOURCE)
}

#[test]
fn check_summarizes_the_file() {
    let r = doc().check();
    assert!(r.ok, "{:?}", r.diagnostics);
    assert_eq!(r.schema, "qf.check.v1");
    assert_eq!(r.deploys.len(), 1);
    assert_eq!(r.deploys[0].id, "Bell@AdaptiveLine");
    assert_eq!(r.deploys[0].range.start.line, 24);
    assert_eq!(r.fabrics[0].sites, 4);
    assert!(r.callables.iter().any(|c| c.name == "Bell"));
}

#[test]
fn diagnostics_carry_editor_positions_and_titles() {
    let d = Document::new(
        "x.qf",
        "qfhdl 0.1;\nmodule M() {\n    qubit q;\n    h q;\n}\n",
    );
    let r = d.check();
    assert!(!r.ok);
    let e = r
        .diagnostics
        .iter()
        .find(|d| d.code == "E1005")
        .expect("leak");
    assert!(e.title.is_some());
    let range = e.range.unwrap();
    assert_eq!(range.start.line, 2);
    assert!(!e.suggestions.is_empty());
    let text = e.render("x.qf", d.source(), false);
    assert!(text.contains("E1005") && text.contains("x.qf:3"), "{text}");
    // Errors block everything downstream, with the diagnostics attached.
    match d.elaborate("M", &[]) {
        Err(ApiError::Diagnostics { diagnostics }) => {
            assert!(diagnostics.iter().any(|d| d.code == "E1005"))
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn run_is_seeded_and_exact() {
    let cfg = RunConfig {
        shots: 1000,
        seed: 7,
        ..RunConfig::default()
    };
    let a = doc().run("Bell", &[], &cfg).unwrap();
    let b = doc().run("Bell", &[], &cfg).unwrap();
    assert_eq!(a.counts, b.counts);
    let exact = a.exact.unwrap().outcomes;
    assert_eq!(
        exact.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        ["00", "11"]
    );
}

#[test]
fn build_verifies_and_seals_a_reproducible_qfc() {
    let d = doc();
    let b = d.build(None, &BuildOptions::default()).unwrap();
    assert_eq!(b.deploy, "Bell@AdaptiveLine");
    let v = b.verification.as_ref().unwrap();
    assert_eq!(serde_json::to_value(v.verdict).unwrap(), "verified");
    let qfc = b.qfc.expect("sealed QFC");
    assert_eq!(qfc["schema"], "qf.qfc.v1");
    assert_eq!(qfc["deploy"]["id"], "Bell@AdaptiveLine");
    assert_eq!(qfc["plan"]["candidate"]["metrics"]["latency"], 1_250_000);
    assert!(
        qfc["deploy"]["contract"]
            .as_str()
            .unwrap()
            .contains("require latency <= 2us;")
    );
    assert_eq!(qfc["verification"]["verdict"], "verified");

    let text = qf_qfc::to_pretty(&qfc).unwrap();
    // Reading back preserves the document up to canonical form (JCS writes `1.0` as `1`).
    let canon = |v: &serde_json::Value| qf_qfc::canonicalize(v).unwrap();
    assert_eq!(canon(&open_qfc(&text).unwrap()), canon(&qfc));
    // Same source, same tool → byte-identical file.
    let again = qf_qfc::to_pretty(
        &d.build(None, &BuildOptions::default())
            .unwrap()
            .qfc
            .unwrap(),
    )
    .unwrap();
    assert_eq!(text, again);
    let r = d.reproduce(&text).unwrap();
    assert!(r.reproduced && r.source_matches && r.tool_matches, "{r:?}");
    assert!(r.differences.is_empty());

    // A different contract gives a different, honestly reported, result.
    let edited = Document::new(
        "bell.qf",
        SOURCE.replace("require qubits <= 4;", "require qubits <= 2;"),
    );
    let r = edited.reproduce(&text).unwrap();
    assert!(!r.reproduced && !r.source_matches);
    assert!(r.differences.contains(&"source".to_owned()), "{r:?}");

    // Tampering is detected.
    let tampered = text.replace("1250000", "1000000");
    assert!(matches!(open_qfc(&tampered), Err(ApiError::Qfc { .. })));
}

#[test]
fn deploy_selection_is_explicit() {
    let two = format!("{SOURCE}\ndeploy Bell on AdaptiveLine {{ prefer minimize latency; }}\n");
    let d = Document::new("two.qf", two);
    match d.build(None, &BuildOptions::default()) {
        Err(ApiError::NotFound { candidates, .. }) => assert_eq!(candidates.len(), 2),
        other => panic!("{other:?}"),
    }
    match doc().build(Some("Nope"), &BuildOptions::default()) {
        Err(ApiError::NotFound { candidates, .. }) => assert_eq!(candidates, ["Bell@AdaptiveLine"]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn export_logical_and_physical() {
    let d = doc();
    let logical = d
        .export_openqasm(
            &ExportTarget::Logical {
                module: "Bell".into(),
                generic_args: vec![],
            },
            &ExportOptions::default(),
        )
        .unwrap();
    assert!(logical.text.contains("cx q[0], q[1];"), "{}", logical.text);
    let physical = d
        .export_openqasm(
            &ExportTarget::Physical {
                deploy: None,
                require_verified: false,
            },
            &ExportOptions::default(),
        )
        .unwrap();
    assert!(physical.text.contains("qubit[4] q;"), "{}", physical.text);
    assert!(
        physical
            .text
            .contains("// Physical plan verified by the independent verifier"),
        "{}",
        physical.text
    );
    // The coupler reconfiguration has no OpenQASM statement: a stated loss.
    assert!(!physical.report.is_lossless());
}

#[test]
fn import_returns_checked_qfhdl() {
    let r = import_openqasm("OPENQASM 3.0;\ninclude \"stdgates.inc\";\nqubit[2] q;\nbit[2] c;\nh q[0];\ncx q[0], q[1];\nc = measure q;\n", "Bell").unwrap();
    assert_eq!(r.schema, "qf.import.v1");
    let d = Document::new("bell.qf", r.source);
    assert!(d.check().ok);
    assert_eq!(
        d.run("Bell", &[], &RunConfig::default())
            .unwrap()
            .exact
            .unwrap()
            .outcomes
            .len(),
        2
    );
}

#[test]
fn oracle_reproduces_appendix_a2() {
    assert_eq!(oracle_line_cx(3, 0, 2, true).unwrap().min_cx, 4);
    assert_eq!(oracle_line_cx(3, 0, 2, false).unwrap().min_cx, 4);
    assert_eq!(oracle_line_cx(4, 0, 3, false).unwrap().min_cx, 7);
    assert_eq!(oracle_line_cx(4, 0, 3, true).unwrap().min_cx, 8);
    assert!(matches!(
        oracle_line_cx(3, 1, 1, true),
        Err(ApiError::Invalid { .. })
    ));
}

#[test]
fn explain_and_error_json() {
    let e = explain("e1005").unwrap();
    assert_eq!(e.code, "E1005");
    let err = explain("E9999").unwrap_err();
    let j = err.to_json();
    assert_eq!(j["schema"], "qf.error.v1");
    assert_eq!(j["kind"], "not_found");
    assert!(j["candidates"].as_array().is_some());
}

#[test]
fn hover_and_definition() {
    let d = doc();
    let use_site = SOURCE.find("cx a, b").unwrap() + 3;
    let def = d.definition(use_site).expect("definition of `a`");
    assert_eq!(def.start.line, 2);
    assert!(d.hover(use_site).is_some());
}

#[test]
fn undecided_physical_plan_is_exported_marked_as_not_verified() {
    // No durations: `require latency` cannot be decided, so the verdict is
    // inconclusive. The export says so in the text and in its report.
    let source = SOURCE
        .replace("    duration h = 50ns;\n", "")
        .replace("    duration cx = 100ns;\n", "");
    let d = Document::new("bell.qf", source);
    let t = d
        .export_openqasm(
            &ExportTarget::Physical {
                deploy: None,
                require_verified: false,
            },
            &ExportOptions::default(),
        )
        .unwrap();
    assert!(
        t.text.contains("// Physical plan NOT VERIFIED"),
        "{}",
        t.text
    );
    assert!(
        t.report
            .entries
            .iter()
            .any(|e| e.message.contains("no verification guarantee"))
    );
}
