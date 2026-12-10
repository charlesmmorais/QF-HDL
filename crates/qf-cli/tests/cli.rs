//! The `qf` binary: outputs, JSON schemas and exit codes.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BELL: &str = "qfhdl 0.1;
module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric TinyLine {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
}

deploy Bell on TinyLine { place ctrl at 0; place target at 2; prefer minimize two_qubit_gates; }
";

/// A fresh directory per test, removed when the test ends.
struct Workdir(PathBuf);

impl Drop for Workdir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Workdir {
    type Target = PathBuf;
    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

fn workdir(test: &str) -> Workdir {
    let d = std::env::temp_dir().join(format!("qf-cli-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Workdir(d)
}

fn qf(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_qf"))
        .args(args)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn json(o: &Output) -> serde_json::Value {
    serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(o)))
}

#[test]
fn check_reports_diagnostics_and_exit_code() {
    let d = workdir("check");
    std::fs::write(d.join("ok.qf"), BELL).unwrap();
    std::fs::write(
        d.join("leak.qf"),
        "qfhdl 0.1;\nmodule M() {\n    qubit q;\n    h q;\n}\n",
    )
    .unwrap();
    let ok = qf(&d, &["check", "ok.qf"]);
    assert_eq!(code(&ok), 0, "{}", stderr(&ok));
    let bad = qf(&d, &["check", "leak.qf"]);
    assert_eq!(code(&bad), 1);
    assert!(stderr(&bad).contains("E1005"), "{}", stderr(&bad));
    assert!(
        !stderr(&bad).contains('\x1b'),
        "NO_COLOR must disable escapes"
    );
    let j = json(&qf(&d, &["check", "leak.qf", "--json"]));
    assert_eq!(j["schema"], "qf.check.v1");
    assert_eq!(j["ok"], false);
    assert_eq!(j["diagnostics"][0]["range"]["start"]["line"], 2);
}

#[test]
fn build_writes_a_qfc_that_verifies_and_reproduces() {
    let d = workdir("build");
    std::fs::write(d.join("bell.qf"), BELL).unwrap();
    let b = qf(&d, &["build", "bell.qf"]);
    assert_eq!(code(&b), 0, "{}{}", stdout(&b), stderr(&b));
    assert!(stdout(&b).contains("verified"), "{}", stdout(&b));
    assert!(d.join("bell.qfc").exists());
    assert_eq!(code(&qf(&d, &["verify", "bell.qfc"])), 0);
    let r = json(&qf(
        &d,
        &["verify", "bell.qfc", "--source", "bell.qf", "--json"],
    ));
    assert_eq!(r["reproduced"], true);

    // A changed contract no longer reproduces the recorded plan.
    std::fs::write(
        d.join("bell.qf"),
        BELL.replace("place target at 2;", "place target at 1;"),
    )
    .unwrap();
    let r = qf(&d, &["verify", "bell.qfc", "--source", "bell.qf"]);
    assert_eq!(code(&r), 1);
    assert!(stdout(&r).contains("not reproduced"), "{}", stdout(&r));

    // Tampering breaks integrity.
    let text = std::fs::read_to_string(d.join("bell.qfc")).unwrap();
    std::fs::write(
        d.join("bell.qfc"),
        text.replacen("\"swaps\": 0", "\"swaps\": 9", 1),
    )
    .unwrap();
    let t = qf(&d, &["verify", "bell.qfc", "--json"]);
    assert_eq!(code(&t), 1);
    assert_eq!(json(&t)["kind"], "qfc");
}

#[test]
fn run_is_reproducible_by_seed() {
    let d = workdir("run");
    std::fs::write(d.join("bell.qf"), BELL).unwrap();
    let a = json(&qf(
        &d,
        &["run", "bell.qf", "--shots", "500", "--seed", "3", "--json"],
    ));
    let b = json(&qf(
        &d,
        &["run", "bell.qf", "--shots", "500", "--seed", "3", "--json"],
    ));
    assert_eq!(a["counts"], b["counts"]);
    assert_eq!(a["exact"]["outcomes"].as_array().unwrap().len(), 2);
}

/// `examples/teleport-relay.qfhdl` binds the qubit returned by a module call
/// (revision 6); two teleportation hops preserve ry(0.7)|0⟩ exactly.
#[test]
fn module_results_are_bound_end_to_end() {
    let d = workdir("relay");
    let example =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/teleport-relay.qfhdl");
    std::fs::copy(example, d.join("relay.qfhdl")).unwrap();
    let c = qf(&d, &["check", "relay.qfhdl"]);
    assert_eq!(code(&c), 0, "{}", stderr(&c));
    let r = json(&qf(
        &d,
        &["run", "relay.qfhdl", "--module", "Relay", "--json"],
    ));
    let p1 = r["exact"]["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o[0] == "1")
        .and_then(|o| o[1].as_f64())
        .unwrap_or_else(|| panic!("no exact outcome `1`: {r}"));
    assert!((p1 - 0.35f64.sin().powi(2)).abs() < 1e-12, "{p1}");

    // Using the consumed argument again is rejected.
    let src = std::fs::read_to_string(d.join("relay.qfhdl"))
        .unwrap()
        .replace(
            "    let far = Teleport(hop);",
            "    let far = Teleport(hop);
    h hop;",
        );
    std::fs::write(d.join("reuse.qfhdl"), src).unwrap();
    let bad = qf(&d, &["check", "reuse.qfhdl"]);
    assert_eq!(code(&bad), 1);
    assert!(stderr(&bad).contains("E1001"), "{}", stderr(&bad));
}

#[test]
fn openqasm_round_trip_through_the_cli() {
    let d = workdir("qasm");
    std::fs::write(d.join("bell.qf"), BELL).unwrap();
    let e = qf(&d, &["export", "bell.qf", "-o", "bell.qasm"]);
    assert_eq!(code(&e), 0, "{}", stderr(&e));
    let i = qf(&d, &["import", "bell.qasm", "-o", "back.qf"]);
    assert_eq!(code(&i), 0, "{}", stderr(&i));
    let back = std::fs::read_to_string(d.join("back.qf")).unwrap();
    assert!(back.contains("module Bell()"), "{back}");
    assert_eq!(code(&qf(&d, &["check", "back.qf"])), 0);
    let phys = qf(&d, &["export", "bell.qf", "--physical"]);
    assert!(stdout(&phys).contains("qubit[3] q;"), "{}", stdout(&phys));
}

#[test]
fn require_verified_refuses_an_inconclusive_physical_export() {
    let d = workdir("strict-export");
    // TinyLine declares no durations, so `require latency` cannot be decided.
    let undecidable = BELL.replace(
        "prefer minimize two_qubit_gates;",
        "require latency <= 2us; prefer minimize two_qubit_gates;",
    );
    std::fs::write(d.join("bell.qf"), BELL).unwrap();
    std::fs::write(d.join("undecided.qf"), undecidable).unwrap();

    let verified = qf(
        &d,
        &["export", "bell.qf", "--physical", "--require-verified"],
    );
    assert_eq!(code(&verified), 0, "{}", stderr(&verified));
    assert!(stdout(&verified).contains("verified by the independent verifier"));

    let lenient = qf(&d, &["export", "undecided.qf", "--physical"]);
    assert_eq!(code(&lenient), 0, "{}", stderr(&lenient));
    assert!(stdout(&lenient).contains("NOT VERIFIED"));

    let strict = qf(
        &d,
        &["export", "undecided.qf", "--physical", "--require-verified"],
    );
    assert_eq!(code(&strict), 1);
    assert!(stdout(&strict).is_empty(), "nothing is exported");
    let err = stderr(&strict);
    assert!(
        err.contains("could not decide require latency <= 2us"),
        "{err}"
    );
    assert!(err.contains("help: declare a `duration`"), "{err}");

    let j = qf(
        &d,
        &[
            "export",
            "undecided.qf",
            "--physical",
            "--require-verified",
            "--json",
        ],
    );
    assert_eq!(json(&j)["kind"], "not_verified");

    let logical = qf(&d, &["export", "bell.qf", "--require-verified"]);
    assert_eq!(code(&logical), 2);
}

#[test]
fn usage_errors_exit_with_two() {
    let d = workdir("usage");
    std::fs::write(d.join("bell.qf"), BELL).unwrap();
    assert_eq!(code(&qf(&d, &["check", "missing.qf"])), 2);
    let o = qf(&d, &["build", "bell.qf", "--deploy", "Nope", "--json"]);
    assert_eq!(code(&o), 2);
    assert_eq!(json(&o)["candidates"][0], "Bell@TinyLine");
    assert_eq!(code(&qf(&d, &["explain", "E9999"])), 2);
    assert_eq!(
        code(&qf(
            &d,
            &["oracle", "--qubits", "3", "--control", "1", "--target", "1"]
        )),
        2
    );
}

#[test]
fn explain_and_oracle() {
    let d = workdir("explain");
    assert!(stdout(&qf(&d, &["explain", "e1005"])).contains("E1005"));
    let o = json(&qf(
        &d,
        &[
            "oracle",
            "--qubits",
            "3",
            "--control",
            "0",
            "--target",
            "2",
            "--restore",
            "--json",
        ],
    ));
    assert_eq!(o["min_cx"], 4);
}

#[test]
fn mcp_over_stdio() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_qf"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        let msgs = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"qfhdl_explain","arguments":{"code":"E1005"}}}"#,
        ];
        for m in msgs {
            writeln!(stdin, "{m}").unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let lines: Vec<serde_json::Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(lines[1]["result"]["structuredContent"]["code"], "E1005");
}
