//! Executable documentation: the harness shared by the tutorial
//! (`tests/tutorial.rs`) and the reference manual (`tests/manual.rs`).
//!
//! A document is replayed from top to bottom in a scratch directory:
//!
//! - `<!-- file: NAME -->` names the fenced block that follows it. With
//!   [`Files::Compare`] a ```` ```qfhdl ```` block must match `programs/NAME`
//!   once `//` comments are removed (the tutorial translates comments); with
//!   [`Files::Write`] the block, of any language, is written to `NAME`;
//! - `<!-- edit: FILE | OLD | NEW -->` replaces the single occurrence of `OLD`
//!   in the working copy of `FILE`, standing for an edit the reader makes by
//!   hand (`\n` in `OLD` or `NEW` stands for a line break);
//! - a ```` ```console ```` block holds `$ qf …` commands, each followed by its
//!   expected output (standard output and standard error, in either order).
//!   Lines are compared exactly after trimming trailing spaces; `[..]` in an
//!   expected line matches any text. Every command must succeed, unless the
//!   fence says ```` ```console fails ````, in which case every command of the
//!   block must fail.
//!
//! The executable prints its own name in `--help`; `qf.exe` is shown as `qf`
//! so that the documents read the same on every platform.
//!
//! Setting `QF_DOCS_BLESS=1` rewrites the expected output of every command
//! whose output differs with the actual output, standard error first, instead
//! of failing (the exit status is still checked). Outputs that still match are
//! kept as written, with their order and wildcards. Review the resulting diff.

// Each test crate that includes this module uses a subset of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// What `<!-- file: NAME -->` means for the following block.
#[derive(Debug, Clone, Copy)]
pub enum Files<'a> {
    /// The block is a listing of `programs/NAME`, a file shipped with the
    /// documents and copied into the scratch directory beforehand.
    Compare(&'a Path),
    /// The block is the content of `NAME`, written to the scratch directory.
    Write,
}

/// What a replay did, for cross-document checks.
#[derive(Debug, Default)]
pub struct Replay {
    /// Every command run, in order.
    pub commands: Vec<String>,
    /// Files written with [`Files::Write`], in order.
    pub written: Vec<String>,
}

/// A fresh, empty scratch directory named after `label`.
pub fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(label);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch directory");
    dir
}

/// Copy every regular file of `from` into `to`.
pub fn copy_files(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from).unwrap_or_else(|e| panic!("{}: {e}", from.display())) {
        let path = entry.expect("entry").path();
        if path.is_file() {
            std::fs::copy(&path, to.join(path.file_name().expect("name"))).expect("copy");
        }
    }
}

/// Markdown files of `dir` whose name starts with a digit, sorted.
pub fn numbered_markdown(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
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

/// The two-digit number that starts a file name.
pub fn number(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.get(..2))
        .unwrap_or("")
        .to_owned()
}

pub fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

pub fn without_comments(src: &str) -> Vec<String> {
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

pub fn line_matches(expected: &str, actual: &str) -> bool {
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

/// The output of one command.
pub struct Output {
    pub success: bool,
    pub stdout: Vec<String>,
    pub stderr: Vec<String>,
}

impl Output {
    /// Both orders a terminal may show: standard output first, or standard
    /// error first (diagnostics are printed before a final summary).
    pub fn orders(&self) -> [Vec<String>; 2] {
        [
            [self.stdout.clone(), self.stderr.clone()].concat(),
            [self.stderr.clone(), self.stdout.clone()].concat(),
        ]
    }

    /// The order used when blessing: diagnostics (standard error) first.
    pub fn blessed(&self) -> Vec<String> {
        let mut v = self.orders()[1].clone();
        while v.last().is_some_and(String::is_empty) {
            v.pop();
        }
        v
    }
}

/// Runs a `qf` command in `dir`.
pub fn run(dir: &Path, command: &str) -> Output {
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
            .map(|l| l.trim_end().replace("qf.exe", "qf"))
            .collect()
    };
    Output {
        success: out.status.success(),
        stdout: lines(&out.stdout),
        stderr: lines(&out.stderr),
    }
}

pub fn output_matches(expected: &[String], actual: &[String]) -> bool {
    let trim =
        |v: &[String]| -> usize { v.len() - v.iter().rev().take_while(|l| l.is_empty()).count() };
    let (expected, actual) = (&expected[..trim(expected)], &actual[..trim(actual)]);
    expected.len() == actual.len() && expected.iter().zip(actual).all(|(e, a)| line_matches(e, a))
}

fn blessing() -> bool {
    std::env::var_os("QF_DOCS_BLESS").is_some_and(|v| v == "1")
}

/// A directive comment `<!-- NAME: BODY -->`. Only leading space is removed
/// from `BODY`: in `edit`, the space before `-->` separates an empty `NEW`.
fn directive<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.trim()
        .strip_prefix("<!--")?
        .trim_start()
        .strip_prefix(name)?
        .strip_prefix(':')?
        .strip_suffix("-->")
        .map(str::trim_start)
}

/// Replays `doc` in `dir` and returns what it did.
pub fn replay(doc: &Path, dir: &Path, files: Files<'_>) -> Replay {
    let name = doc.display().to_string();
    let text = read_text(doc);
    let source: Vec<&str> = text.lines().collect();
    let mut done = Replay::default();
    let mut pending_file: Option<String> = None;
    // (first line, end line, replacement) of expected outputs, when blessing.
    let mut blessed: Vec<(usize, usize, Vec<String>)> = Vec::new();
    let mut n = 0;

    while n < source.len() {
        let at = format!("{name}:{}", n + 1);
        let line = source[n];
        n += 1;
        if let Some(file) = directive(line, "file") {
            pending_file = Some(file.trim().to_owned());
        } else if let Some(edit) = directive(line, "edit") {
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
        } else if let Some(info) = line.trim().strip_prefix("```") {
            let info = info.trim().to_owned();
            let start = n;
            while n < source.len() && source[n].trim() != "```" {
                n += 1;
            }
            assert!(n < source.len(), "{at}: unterminated fenced block");
            let body: Vec<String> = source[start..n].iter().map(|l| (*l).to_owned()).collect();
            n += 1;
            let file = pending_file.take();
            match (files, file) {
                (Files::Compare(programs), Some(file)) if info == "qfhdl" => {
                    let program = read_text(&programs.join(&file));
                    assert_eq!(
                        without_comments(&body.join("\n")),
                        without_comments(&program),
                        "{at}: the listing differs from programs/{file}"
                    );
                }
                (Files::Write, Some(file)) => {
                    assert!(
                        !file.contains(['/', '\\']) && !file.starts_with('.'),
                        "{at}: `{file}` must be a plain file name"
                    );
                    let mut content = body.join("\n");
                    content.push('\n');
                    std::fs::write(dir.join(&file), content).expect("write example");
                    done.written.push(file);
                }
                _ => {}
            }
            if info == "console" || info == "console fails" {
                let should_fail = info.ends_with("fails");
                let mut i = 0;
                while i < body.len() {
                    let command = body[i]
                        .strip_prefix("$ ")
                        .unwrap_or_else(|| panic!("{at}: a console block starts with `$ `"));
                    let first = start + i + 1;
                    let mut expected = Vec::new();
                    i += 1;
                    while i < body.len() && !body[i].starts_with("$ ") {
                        expected.push(body[i].trim_end().to_owned());
                        i += 1;
                    }
                    let out = run(dir, command);
                    assert_eq!(
                        out.success,
                        !should_fail,
                        "{at}: `{command}` {} but the block says otherwise\n{}",
                        if out.success { "succeeded" } else { "failed" },
                        out.orders()[1].join("\n")
                    );
                    let matches = out
                        .orders()
                        .iter()
                        .any(|actual| output_matches(&expected, actual));
                    if blessing() {
                        // Keep outputs that still match, with their order and wildcards.
                        if !matches {
                            blessed.push((first, start + i, out.blessed()));
                        }
                    } else {
                        assert!(
                            matches,
                            "{at}: output of `{command}` differs\n--- expected\n{}\n--- actual\n{}",
                            expected.join("\n"),
                            out.orders()[1].join("\n")
                        );
                    }
                    done.commands.push(command.to_owned());
                }
            }
        }
    }
    assert!(
        pending_file.is_none(),
        "{name}: a `file` directive is not followed by a fenced block"
    );
    if !blessed.is_empty() {
        let mut lines: Vec<String> = source.iter().map(|l| (*l).to_owned()).collect();
        for (from, to, with) in blessed.into_iter().rev() {
            lines.splice(from..to, with);
        }
        let mut out = lines.join("\n");
        out.push('\n');
        std::fs::write(doc, out).expect("bless document");
    }
    done
}

#[test]
fn wildcard_matching() {
    assert!(line_matches("sha-256 [..]", "sha-256 82afdb7e"));
    assert!(line_matches("a [..] c [..] e", "a b c d e"));
    assert!(!line_matches("a [..] c", "a b d"));
    assert!(line_matches("exact", "exact"));
}

#[test]
fn directives_are_recognized() {
    assert_eq!(
        directive("<!-- file: a.qfhdl -->", "file"),
        Some("a.qfhdl ")
    );
    assert_eq!(
        directive("  <!--edit: f | a | -->", "edit"),
        Some("f | a | ")
    );
    assert_eq!(directive("<!-- files: x -->", "file"), None);
}
