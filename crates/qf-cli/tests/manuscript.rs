//! The manuscript's teaching examples are real programs.
//!
//! Appendix C.1 only parses each fragment. This test backs the stronger claims
//! that §5 and §8.2 make since revision 6: the `qfhdl` blocks of a section,
//! assembled into one file in document order, pass the full `qf check` with no
//! errors and no warnings. Both the Portuguese (normative) and the English
//! manuscript are checked, so a translation cannot drift into an invalid program.

use std::path::PathBuf;
use std::process::Command;

const MANUSCRIPTS: [&str; 2] = [
    "QF-HDL-v0.1-Manuscrito-de-Pesquisa.md",
    "QF-HDL-v0.1-Research-Manuscript.md",
];

fn manuscript(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/spec")
        .join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The text of the section whose heading starts with `start`, up to the next
/// heading of the same or a higher level.
fn section<'a>(text: &'a str, start: &str) -> &'a str {
    let at = text
        .find(&format!("\n{start}"))
        .unwrap_or_else(|| panic!("no heading starting with {start:?}"))
        + 1;
    let level = start.chars().take_while(|c| *c == '#').count();
    let rest = &text[at..];
    let end = rest
        .match_indices('\n')
        .map(|(i, _)| i + 1)
        .find(|&i| {
            let hashes = rest[i..].chars().take_while(|c| *c == '#').count();
            (1..=level).contains(&hashes) && rest[i + hashes..].starts_with(' ')
        })
        .unwrap_or(rest.len());
    &rest[..end]
}

/// The section's `qfhdl` blocks as one source file, with a single version line.
fn assembled(section: &str) -> String {
    let mut source = String::from("qfhdl 0.1;\n");
    let mut blocks = 0;
    let mut lines = section.lines();
    while let Some(line) = lines.next() {
        if line.trim() != "~~~qfhdl" {
            continue;
        }
        blocks += 1;
        for code in lines.by_ref() {
            if code.trim() == "~~~" {
                break;
            }
            if code.trim() != "qfhdl 0.1;" {
                source.push_str(code);
                source.push('\n');
            }
        }
    }
    assert!(blocks > 0, "section has no qfhdl blocks");
    source
}

fn check_section(manuscript_name: &str, heading: &str, expect: &str) {
    let text = manuscript(manuscript_name);
    let source = assembled(section(&text, heading));
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("manuscript");
    std::fs::create_dir_all(&dir).expect("scratch directory");
    let slug: String = heading
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let stem = manuscript_name.trim_end_matches(".md");
    let file = dir.join(format!("{stem}-{slug}.qfhdl"));
    std::fs::write(&file, &source).expect("write assembled source");

    let out = Command::new(env!("CARGO_BIN_EXE_qf"))
        .arg("check")
        .arg(&file)
        .output()
        .expect("run qf");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && stdout.contains(expect),
        "{manuscript_name} {heading}: expected `{expect}`\n--- stdout\n{stdout}\n--- stderr\n{stderr}\n--- source\n{source}"
    );
}

#[test]
fn section_5_examples_pass_the_full_check() {
    for (name, heading) in MANUSCRIPTS
        .into_iter()
        .zip(["## 5. Aprender a QF-HDL", "## 5. Learning QF-HDL"])
    {
        check_section(
            name,
            heading,
            "ok: 0 error(s), 0 warning(s); 5 callable(s), 1 fabric(s), 3 deployment(s)",
        );
    }
}

#[test]
fn teleportation_and_relay_pass_the_full_check() {
    for (name, heading) in MANUSCRIPTS.into_iter().zip([
        "### 8.2 Teleportação passo a passo",
        "### 8.2 Teleportation step by step",
    ]) {
        check_section(
            name,
            heading,
            "ok: 0 error(s), 0 warning(s); 2 callable(s), 0 fabric(s), 0 deployment(s)",
        );
    }
}
