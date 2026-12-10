//! The reference manual (`docs/manual/`) is checked against the tools and the
//! specification it describes:
//!
//! - every chapter, in both languages, is replayed with the harness of
//!   `support/mod.rs`: each example file is written to a scratch directory and
//!   every `qf` command must produce the documented output; each example file
//!   must be used by a command of its chapter;
//! - the Portuguese and English manuals have the same chapters, headings
//!   levels, directives and fenced blocks (byte-identical: examples carry no
//!   comments to translate);
//! - every `ebnf` block is an excerpt of the manuscript grammar (§11), never a
//!   rewrite: each production appears there verbatim;
//! - the diagnostics appendix lists exactly the catalog of `qf explain`, in
//!   order and with the same titles;
//! - the CLI reference shows `--help` for every subcommand of `qf` (the replay
//!   then requires the printed help to be current);
//! - relative links resolve, including `#anchors` into Markdown files (GitHub
//!   heading slugs), and links to the manuscripts appear only in the closing
//!   "Especificação"/"Specification" section of a chapter, so that moving the
//!   manuscripts touches one known place per chapter.

mod support;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use support::{Files, number, numbered_markdown, read_text, replay, run, scratch};

const LANGS: [&str; 2] = ["pt-BR", "en"];
/// Title of the closing section that holds the links to the manuscripts.
const SPEC_SECTION: [&str; 2] = ["## Especificação", "## Specification"];
/// The normative manuscript, whose §11 holds the grammar.
const MANUSCRIPT: &str = "docs/spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md";
/// File-name prefix shared by both manuscripts.
const MANUSCRIPT_PREFIX: &str = "QF-HDL-v0.1-";
/// Chapter number of the diagnostics appendix and of the CLI reference.
const DIAGNOSTICS: &str = "17";
const CLI: &str = "16";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn manual() -> PathBuf {
    root().join("docs/manual")
}

fn chapters(lang: &str) -> Vec<PathBuf> {
    numbered_markdown(&manual().join(lang))
}

/// Every Markdown file of the manual in one language: index and chapters.
fn documents(lang: &str) -> Vec<PathBuf> {
    let mut v = vec![manual().join(lang).join("README.md")];
    v.extend(chapters(lang));
    v
}

fn chapter(lang: &str, n: &str) -> PathBuf {
    chapters(lang)
        .into_iter()
        .find(|p| number(p) == n)
        .unwrap_or_else(|| panic!("docs/manual/{lang} has no chapter {n}"))
}

/// Fenced blocks as (info string, body), in order.
fn fenced(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, String)> = None;
    for line in text.lines() {
        match &mut cur {
            None => {
                if let Some(info) = line.trim().strip_prefix("```") {
                    cur = Some((info.trim().to_owned(), String::new()));
                }
            }
            Some(_) if line.trim() == "```" => out.extend(cur.take()),
            Some((_, body)) => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    assert!(cur.is_none(), "unterminated fenced block");
    out
}

/// Lines outside fenced blocks.
fn prose(text: &str) -> Vec<&str> {
    let mut inside = false;
    text.lines()
        .filter(|l| {
            if l.trim().starts_with("```") {
                inside = !inside;
                return false;
            }
            !inside
        })
        .collect()
}

/// Structure that must not depend on the language: heading levels and
/// `<!-- … -->` directives, in order.
fn skeleton(text: &str) -> Vec<String> {
    prose(text)
        .into_iter()
        .filter_map(|l| {
            if l.starts_with('#') {
                Some(l.chars().take_while(|c| *c == '#').collect())
            } else if l.trim_start().starts_with("<!--") {
                Some(l.trim().to_owned())
            } else {
                None
            }
        })
        .collect()
}

/// Targets of inline Markdown links `[text](target)` in prose.
fn links(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut inside = false;
    for (n, line) in text.lines().enumerate() {
        if line.trim().starts_with("```") {
            inside = !inside;
            continue;
        }
        if inside {
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            if let Some(end) = rest.find(')') {
                out.push((n + 1, rest[..end].to_owned()));
                rest = &rest[end..];
            }
        }
    }
    out
}

#[test]
fn every_manual_example_runs_as_documented() {
    for lang in LANGS {
        let docs = chapters(lang);
        assert!(!docs.is_empty(), "docs/manual/{lang} has no chapters");
        for doc in docs {
            let stem = doc.file_stem().and_then(|s| s.to_str()).unwrap_or("x");
            let dir = scratch(&format!("manual-{lang}-{stem}"));
            let done = replay(&doc, &dir, Files::Write);
            for file in &done.written {
                assert!(
                    done.commands
                        .iter()
                        .any(|c| c.split_whitespace().any(|w| w == file)),
                    "{}: example `{file}` is never used by a `qf` command",
                    doc.display()
                );
            }
        }
    }
}

#[test]
fn both_languages_have_the_same_chapters_and_examples() {
    let [pt, en] = LANGS.map(documents);
    assert_eq!(
        pt.iter().map(|p| number(p)).collect::<Vec<_>>(),
        en.iter().map(|p| number(p)).collect::<Vec<_>>(),
        "both languages need the same chapter numbers"
    );
    for (p, e) in pt.iter().zip(&en) {
        let (tp, te) = (read_text(p), read_text(e));
        assert_eq!(
            fenced(&tp),
            fenced(&te),
            "{} and {} must have identical fenced blocks",
            p.display(),
            e.display()
        );
        assert_eq!(
            skeleton(&tp),
            skeleton(&te),
            "{} and {} must have the same headings and directives",
            p.display(),
            e.display()
        );
    }
}

/// The grammar of manuscript §11, line by line.
fn manuscript_grammar() -> Vec<String> {
    let text = read_text(&root().join(MANUSCRIPT));
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        if line.trim_end() == "~~~ebnf" {
            inside = true;
        } else if inside && line.trim_end() == "~~~" {
            break;
        } else if inside {
            out.push(line.trim_end().to_owned());
        }
    }
    assert!(!out.is_empty(), "{MANUSCRIPT} has no EBNF block");
    out
}

/// Split a grammar excerpt into productions (a production continues on lines
/// that start with whitespace).
fn productions(body: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in body.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        if line.starts_with(char::is_whitespace) {
            out.last_mut()
                .unwrap_or_else(|| panic!("continuation without a production: {line}"))
                .push(line.to_owned());
        } else {
            out.push(vec![line.to_owned()]);
        }
    }
    out
}

#[test]
fn grammar_excerpts_are_taken_from_the_manuscript() {
    let grammar = manuscript_grammar();
    let mut seen = 0;
    for lang in LANGS {
        for doc in documents(lang) {
            for (info, body) in fenced(&read_text(&doc)) {
                if info != "ebnf" {
                    continue;
                }
                for p in productions(&body) {
                    seen += 1;
                    assert!(
                        grammar.windows(p.len()).any(|w| w == p.as_slice()),
                        "{}: this production is not in §11 of {MANUSCRIPT}:\n{}",
                        doc.display(),
                        p.join("\n")
                    );
                }
            }
        }
    }
    assert!(seen > 0, "the manual quotes no grammar");
}

#[test]
fn diagnostics_appendix_matches_the_catalog() {
    let catalog: Vec<(String, String)> = qf_api::catalog()
        .iter()
        .map(|c| (c.code.to_owned(), c.title.to_owned()))
        .collect();
    for lang in LANGS {
        let doc = chapter(lang, DIAGNOSTICS);
        let entries: Vec<(String, String)> = prose(&read_text(&doc))
            .into_iter()
            .filter_map(|l| l.strip_prefix("### "))
            .filter_map(|h| h.split_once(" — "))
            .map(|(code, title)| (code.trim().to_owned(), title.trim().to_owned()))
            .collect();
        assert_eq!(
            entries,
            catalog,
            "{}: one `### CODE — title` heading per catalog entry, in catalog order",
            doc.display()
        );
    }
}

/// Subcommands listed by `qf --help`.
fn subcommands() -> Vec<String> {
    let out = run(&root(), "qf --help");
    assert!(out.success, "qf --help failed");
    let mut names = Vec::new();
    let mut inside = false;
    for line in out.stdout {
        if line == "Commands:" {
            inside = true;
        } else if inside && line.starts_with("  ") {
            let name = line.split_whitespace().next().unwrap_or("").to_owned();
            if name != "help" {
                names.push(name);
            }
        } else if inside {
            break;
        }
    }
    assert!(!names.is_empty(), "no subcommands found in `qf --help`");
    names
}

#[test]
fn cli_reference_shows_the_help_of_every_subcommand() {
    let wanted: BTreeSet<String> = std::iter::once("qf --help".to_owned())
        .chain(subcommands().into_iter().map(|s| format!("qf {s} --help")))
        .collect();
    for lang in LANGS {
        let doc = chapter(lang, CLI);
        let shown: BTreeSet<String> = fenced(&read_text(&doc))
            .into_iter()
            .filter(|(info, _)| info == "console")
            .flat_map(|(_, body)| {
                body.lines()
                    .filter_map(|l| l.strip_prefix("$ "))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect();
        let missing: Vec<&String> = wanted.difference(&shown).collect();
        assert!(
            missing.is_empty(),
            "{}: the CLI reference must show {missing:?}",
            doc.display()
        );
    }
}

/// GitHub's anchor for a heading: lowercase, punctuation dropped, spaces as
/// hyphens; repeated headings get `-1`, `-2`, ….
fn anchors(text: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for line in prose(text) {
        let Some(title) = line.strip_prefix('#') else {
            continue;
        };
        let slug: String = title
            .trim_start_matches('#')
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .flat_map(char::to_lowercase)
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let mut candidate = slug.clone();
        let mut n = 0;
        while !seen.insert(candidate.clone()) {
            n += 1;
            candidate = format!("{slug}-{n}");
        }
    }
    seen
}

#[test]
fn links_resolve_and_manuscript_links_stay_in_one_section() {
    for (lang, spec) in LANGS.iter().zip(SPEC_SECTION) {
        for doc in documents(lang) {
            let text = read_text(&doc);
            let spec_at = text
                .lines()
                .position(|l| l.trim_end() == spec)
                .map(|n| n + 1);
            let dir = doc.parent().unwrap_or(Path::new("."));
            for (line, target) in links(&text) {
                if target.contains("://")
                    || target.starts_with('#')
                    || target.starts_with("mailto:")
                {
                    continue;
                }
                let (path, anchor) = target.split_once('#').unwrap_or((&target, ""));
                let file = dir.join(path);
                assert!(
                    file.exists(),
                    "{}:{line}: broken link `{target}`",
                    doc.display()
                );
                if !anchor.is_empty() && path.ends_with(".md") {
                    assert!(
                        anchors(&read_text(&file)).contains(anchor),
                        "{}:{line}: `{path}` has no heading for `#{anchor}`",
                        doc.display()
                    );
                }
                if path.contains(MANUSCRIPT_PREFIX) {
                    assert!(
                        spec_at.is_some_and(|s| line > s),
                        "{}:{line}: link the manuscripts only under `{spec}`",
                        doc.display()
                    );
                }
            }
        }
    }
}

#[test]
fn heading_anchors_follow_github() {
    let a = anchors(
        "# 7.2 Contrato de Síntese (*Synthesis Contract*)
## E1006 — overlapping resources in `parallel`
## Ex
## Ex
",
    );
    assert!(a.contains("72-contrato-de-síntese-synthesis-contract"));
    assert!(a.contains("e1006--overlapping-resources-in-parallel"));
    assert!(a.contains("ex-1"));
}

#[test]
fn production_splitting() {
    let p = productions("a = b ;\nc = d ,\n    e ;\n");
    assert_eq!(p.len(), 2);
    assert_eq!(p[1], vec!["c = d ,".to_owned(), "    e ;".to_owned()]);
}
