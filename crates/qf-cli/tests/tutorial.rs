//! The tutorial (`docs/tutorial/`) is executable documentation. For every
//! lesson, in both languages, this test copies `docs/tutorial/programs/` to a
//! fresh directory and replays the lesson from top to bottom:
//!
//! - a ```` ```qfhdl ```` block preceded by `<!-- file: NAME -->` must match
//!   `programs/NAME` once `//` comments are removed (lessons translate comments);
//! - `<!-- edit: FILE | OLD | NEW -->` replaces the single occurrence of `OLD`
//!   in the working copy of `FILE`, standing for an edit the reader makes by hand
//!   (`\n` in `OLD` or `NEW` stands for a line break);
//! - a ```` ```console ```` block holds `$ qf …` commands, each followed by its
//!   expected output (standard output, then standard error). Lines are compared
//!   exactly after trimming trailing spaces; `[..]` in an expected line matches
//!   any text. Every command must succeed, unless the fence says ```` ```console fails ````,
//!   in which case every command of the block must fail.
//!
//! The same commands, in the same order, must appear in both languages.

use std::path::{Path, PathBuf};
use std::process::Command;

fn tutorial() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/tutorial")
}

fn lessons(lang: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(tutorial().join(lang))
        .unwrap_or_else(|e| panic!("docs/tutorial/{lang}: {e}"))
        .map(|e| e.expect("directory entry").path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.as_bytes()[0].is_ascii_digit() && n.ends_with(".md"))
        })
        .collect();
    v.sort();
    v
}

fn scratch(lesson: &Path) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "tutorial-{}-{}",
        lesson
            .parent()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            .unwrap_or("lang"),
        lesson
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("lesson")
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch directory");
    for entry in std::fs::read_dir(tutorial().join("programs")).expect("programs") {
        let path = entry.expect("entry").path();
        if path.is_file() {
            std::fs::copy(&path, dir.join(path.file_name().expect("name"))).expect("copy");
        }
    }
    dir
}

fn without_comments(src: &str) -> Vec<String> {
    src.replace("\r\n", "\n")
        .lines()
        .map(|l| {
            l.split_once("//")
                .map_or(l, |(code, _)| code)
                .trim_end()
                .to_owned()
        })
        .filter(|l| !l.is_empty())
        .collect()
}

fn line_matches(expected: &str, actual: &str) -> bool {
    let parts: Vec<&str> = expected.split("[..]").collect();
    if parts.len() == 1 {
        return expected == actual;
    }
    let mut rest = actual;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            let Some(r) = rest.strip_prefix(part) else {
                return false;
            };
            rest = r;
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else {
                return false;
            };
            rest = &rest[at + part.len()..];
        }
    }
    true
}

/// Runs a `qf` command and returns its status and its output in the two
/// orders a terminal may show it: standard output first, or standard error
/// first (diagnostics are printed before a final summary).
fn run(dir: &Path, command: &str) -> (bool, [Vec<String>; 2]) {
    let mut words = command.split_whitespace();
    assert_eq!(
        words.next(),
        Some("qf"),
        "only `qf` commands are allowed: {command}"
    );
    let out = Command::new(env!("CARGO_BIN_EXE_qf"))
        .args(words)
        .current_dir(dir)
        .env("NO_COLOR", "1")
        .output()
        .expect("run qf");
    let lines = |bytes: &[u8]| -> Vec<String> {
        String::from_utf8_lossy(bytes)
            .lines()
            .map(|l| l.trim_end().to_owned())
            .collect()
    };
    let (stdout, stderr) = (lines(&out.stdout), lines(&out.stderr));
    let orders = [
        [stdout.clone(), stderr.clone()].concat(),
        [stderr, stdout].concat(),
    ];
    (out.status.success(), orders)
}

fn output_matches(expected: &[String], actual: &[String]) -> bool {
    let trim =
        |v: &[String]| -> usize { v.len() - v.iter().rev().take_while(|l| l.is_empty()).count() };
    let (expected, actual) = (&expected[..trim(expected)], &actual[..trim(actual)]);
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(e, a)| line_matches(e, a))
}

/// Replays one lesson and returns the commands it ran, in order.
fn replay(lesson: &Path) -> Vec<String> {
    let name = lesson.display().to_string();
    let text = std::fs::read_to_string(lesson)
        .expect("lesson")
        .replace("\r\n", "\n");
    let dir = scratch(lesson);
    let mut commands = Vec::new();
    let mut pending_file: Option<String> = None;
    let mut lines = text.lines().enumerate().peekable();

    while let Some((n, line)) = lines.next() {
        let at = format!("{name}:{}", n + 1);
        let trimmed = line.trim();
        if let Some(file) = trimmed
            .strip_prefix("<!-- file:")
            .and_then(|r| r.strip_suffix("-->"))
        {
            pending_file = Some(file.trim().to_owned());
        } else if let Some(edit) = trimmed
            .strip_prefix("<!-- edit:")
            .and_then(|r| r.strip_suffix("-->"))
        {
            let parts: Vec<&str> = edit.split(" | ").map(str::trim).collect();
            let [file, old, new] = parts[..] else {
                panic!("{at}: expected `<!-- edit: FILE | OLD | NEW -->`");
            };
            let (old, new) = (old.replace("\\n", "\n"), new.replace("\\n", "\n"));
            let path = dir.join(file);
            let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(
                src.matches(&old).count(),
                1,
                "{at}: `{old}` must occur once in {file}"
            );
            std::fs::write(&path, src.replacen(&old, &new, 1)).expect("write edit");
        } else if let Some(info) = trimmed.strip_prefix("```") {
            let info = info.trim().to_owned();
            let mut body = Vec::new();
            for (_, l) in lines.by_ref() {
                if l.trim() == "```" {
                    break;
                }
                body.push(l.to_owned());
            }
            let file = pending_file.take();
            if info == "qfhdl" {
                if let Some(file) = file {
                    let program = std::fs::read_to_string(tutorial().join("programs").join(&file))
                        .unwrap_or_else(|e| panic!("{at}: programs/{file}: {e}"));
                    assert_eq!(
                        without_comments(&body.join("\n")),
                        without_comments(&program),
                        "{at}: the listing differs from programs/{file}"
                    );
                }
            } else if info == "console" || info == "console fails" {
                let should_fail = info.ends_with("fails");
                let mut i = 0;
                while i < body.len() {
                    let command = body[i]
                        .strip_prefix("$ ")
                        .unwrap_or_else(|| panic!("{at}: a console block starts with `$ `"));
                    let mut expected = Vec::new();
                    i += 1;
                    while i < body.len() && !body[i].starts_with("$ ") {
                        expected.push(body[i].trim_end().to_owned());
                        i += 1;
                    }
                    let (ok, orders) = run(&dir, command);
                    assert_eq!(
                        ok,
                        !should_fail,
                        "{at}: `{command}` {} but the block says otherwise\n{}",
                        if ok { "succeeded" } else { "failed" },
                        orders[0].join("\n")
                    );
                    assert!(
                        orders
                            .iter()
                            .any(|actual| output_matches(&expected, actual)),
                        "{at}: output of `{command}` differs\n--- expected\n{}\n--- actual\n{}",
                        expected.join("\n"),
                        orders[1].join("\n")
                    );
                    commands.push(command.to_owned());
                }
            }
        }
    }
    commands
}

#[test]
fn every_tutorial_command_produces_the_documented_output() {
    let pt = lessons("pt-BR");
    let en = lessons("en");
    assert!(!pt.is_empty(), "no lessons found");
    let names = |v: &[PathBuf]| -> Vec<String> {
        v.iter()
            .map(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .get(..2)
                    .unwrap_or("")
                    .to_owned()
            })
            .collect()
    };
    assert_eq!(
        names(&pt),
        names(&en),
        "both languages need the same lesson numbers"
    );
    for (p, e) in pt.iter().zip(&en) {
        assert_eq!(
            replay(p),
            replay(e),
            "{} and {} must run the same commands",
            p.display(),
            e.display()
        );
    }
}

#[test]
fn wildcard_matching() {
    assert!(line_matches("sha-256 [..]", "sha-256 82afdb7e"));
    assert!(line_matches("a [..] c [..] e", "a b c d e"));
    assert!(!line_matches("a [..] c", "a b d"));
    assert!(line_matches("exact", "exact"));
}
