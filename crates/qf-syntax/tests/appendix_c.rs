//! Conformance with manuscript Appendix C: every core `~~~qfhdl` block of the
//! manuscript parses (a version prefix is added when missing), experimental
//! blocks are excluded, and the same additional positive and negative cases
//! are accepted / rejected.

use std::path::PathBuf;

fn manuscript() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Extract the bodies of fenced blocks with the given info string.
fn blocks(text: &str, info: &str) -> Vec<String> {
    let fence = format!("~~~{info}");
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        match &mut cur {
            None if line.trim_end() == fence => cur = Some(String::new()),
            Some(body) if line.trim_end() == "~~~" => {
                out.push(std::mem::take(body));
                cur = None;
            }
            Some(body) => {
                body.push_str(line);
                body.push('\n');
            }
            None => {}
        }
    }
    out
}

#[test]
fn manuscript_core_fragments_parse() {
    let text = manuscript();
    let mut core = 0;
    let mut experimental = 0;
    for code in blocks(&text, "qfhdl") {
        if code.trim_start().starts_with("// experimental:") {
            experimental += 1;
            continue;
        }
        let src = if code.trim_start().starts_with("qfhdl") {
            code.clone()
        } else {
            format!("qfhdl 0.1;\n{code}")
        };
        let out = qf_syntax::parse(&src);
        assert!(
            !out.has_errors(),
            "fragment rejected:\n{src}\n{}",
            out.diagnostics
                .iter()
                .map(|d| d.render("fragment", &src, false))
                .collect::<String>()
        );
        core += 1;
    }
    // Appendix C reports: 11 core fragments, 3 experimental extensions excluded.
    assert_eq!((core, experimental), (11, 3));
}

const GOOD: [&str; 4] = [
    "qfhdl 0.1; module M<const N:uint,const K:uint>() {qubit q[N] @port(data); rz(-pi/4) q[0]; if true && !false || 1!=2 {x q[0];}}",
    "qfhdl 0.1; deploy GHZ<5> on F {place data[2] at 5; require latency <= 2us;}",
    "qfhdl 0.1; module M() {qubit q[3]; for i in 1..3 {h q[i];}}",
    "qfhdl 0.1; module M() {qubit q; let r = Teleport(q); let m = GHZ<3>(); Spread<N, 2>(r); let c = n < 3;}",
];

const BAD: [&str; 9] = [
    "qfhdl 0.1; module M(){qubit q; return measure q;}",
    "qfhdl 0.1; module M(){qubit q; h q}",
    "qfhdl 0.1; deploy M on F {place data[] at 1;}",
    "qfhdl 0.1; module M(){qubit measure;}",
    "qfhdl 0.1; module M(){if 1 && {}}",
    "qfhdl 0.1; module M(){qubit q; h q; } junk",
    "qfhdl 0.1; fabric F { error cx = 1us; }",
    "qfhdl 0.1; module M(){let r = adjoint U(q);}",
    "qfhdl 0.1; module M(){G<>(q);}",
];

#[test]
fn appendix_c_additional_cases() {
    for src in GOOD {
        let out = qf_syntax::parse(src);
        assert!(
            !out.has_errors(),
            "rejected valid: {src}\n{:#?}",
            out.diagnostics
        );
    }
    for src in BAD {
        assert!(
            qf_syntax::parse(src).has_errors(),
            "accepted invalid: {src}"
        );
    }
}

#[test]
fn shipped_profiles_parse() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../profiles");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("profiles dir") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "qfhdl") {
            let src = std::fs::read_to_string(&path).expect("read");
            let out = qf_syntax::parse(&src);
            assert!(
                !out.has_errors(),
                "{}: {:#?}",
                path.display(),
                out.diagnostics
            );
            n += 1;
        }
    }
    assert!(n >= 5);
}
