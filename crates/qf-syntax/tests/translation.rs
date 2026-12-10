//! The English manuscript is a translation of the normative Portuguese one.
//! Prose may differ; the specification artifacts may not. Both files must
//! contain the same fenced blocks, in the same order and with the same info
//! strings, and:
//! - the EBNF, JSON, Rust and SSA (`text` without tree) blocks are identical;
//! - QF-HDL blocks are identical once `//` comments are removed, and agree on
//!   the `// experimental:` marker that Appendix C uses to exclude them;
//! - Python blocks are identical once `#` comment lines are removed (the
//!   Appendix C recognizer has no Portuguese comments, so it is byte-equal).
//!
//! Mermaid diagrams and the workspace tree are free text and only need to exist.

use std::path::PathBuf;

fn read(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec")
        .join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// Every fenced `~~~info` block as (info, body), in document order.
fn fenced(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, String)> = None;
    for line in text.lines() {
        match &mut cur {
            None => {
                if let Some(info) = line.strip_prefix("~~~") {
                    cur = Some((info.trim().to_owned(), String::new()));
                }
            }
            Some(_) if line.trim_end() == "~~~" => out.extend(cur.take()),
            Some((_, body)) => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    assert!(cur.is_none(), "unterminated fenced block");
    out
}

fn strip_line_comments(body: &str, marker: &str) -> String {
    body.lines()
        .map(|l| l.split_once(marker).map_or(l, |(code, _)| code).trim_end())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_tree(body: &str) -> bool {
    body.lines().any(|l| l.trim_start().starts_with("crates/"))
}

#[test]
fn english_manuscript_keeps_every_specification_artifact() {
    let pt = fenced(&read("QF-HDL-v0.1-Manuscrito-de-Pesquisa.md"));
    let en = fenced(&read("QF-HDL-v0.1-Research-Manuscript.md"));
    assert_eq!(
        pt.iter().map(|(i, _)| i).collect::<Vec<_>>(),
        en.iter().map(|(i, _)| i).collect::<Vec<_>>(),
        "the two manuscripts must have the same fenced blocks in the same order"
    );
    for (k, ((info, p), (_, e))) in pt.iter().zip(&en).enumerate() {
        let n = k + 1;
        match info.as_str() {
            "qfhdl" => {
                assert_eq!(
                    p.trim_start().starts_with("// experimental:"),
                    e.trim_start().starts_with("// experimental:"),
                    "block {n}: the experimental marker differs"
                );
                assert_eq!(
                    strip_line_comments(p, "//"),
                    strip_line_comments(e, "//"),
                    "block {n}: QF-HDL code differs"
                );
            }
            "python" => assert_eq!(
                strip_line_comments(p, "#"),
                strip_line_comments(e, "#"),
                "block {n}: Python code differs"
            ),
            "mermaid" => {}
            "text" if is_tree(p) => {}
            _ => assert_eq!(p, e, "block {n} (`{info}`) must be identical"),
        }
    }
}

#[test]
fn appendix_c_recognizer_is_byte_identical() {
    let pick = |text: &str| {
        fenced(text)
            .into_iter()
            .find(|(info, body)| info == "python" && body.contains("def grammar_from_ebnf"))
            .expect("Appendix C recognizer")
            .1
    };
    assert_eq!(
        pick(&read("QF-HDL-v0.1-Manuscrito-de-Pesquisa.md")),
        pick(&read("QF-HDL-v0.1-Research-Manuscript.md"))
    );
}
