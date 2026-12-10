//! The tutorial (`docs/tutorial/`) is executable documentation. For every
//! lesson, in both languages, this test copies `docs/tutorial/programs/` to a
//! fresh directory and replays the lesson from top to bottom with the harness
//! of `support/mod.rs`: listings must match the programs, and every `qf`
//! command must produce the documented output.
//!
//! The same commands, in the same order, must appear in both languages.

mod support;

use std::path::{Path, PathBuf};

use support::{Files, copy_files, number, numbered_markdown, replay, scratch};

fn tutorial() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/tutorial")
}

fn replay_lesson(lesson: &Path) -> Vec<String> {
    let lang = lesson
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        .unwrap_or("lang");
    let stem = lesson
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("lesson");
    let dir = scratch(&format!("tutorial-{lang}-{stem}"));
    let programs = tutorial().join("programs");
    copy_files(&programs, &dir);
    replay(lesson, &dir, Files::Compare(&programs)).commands
}

#[test]
fn every_tutorial_command_produces_the_documented_output() {
    let pt = numbered_markdown(&tutorial().join("pt-BR"));
    let en = numbered_markdown(&tutorial().join("en"));
    assert!(!pt.is_empty(), "no lessons found");
    assert_eq!(
        pt.iter().map(|p| number(p)).collect::<Vec<_>>(),
        en.iter().map(|p| number(p)).collect::<Vec<_>>(),
        "both languages need the same lesson numbers"
    );
    for (p, e) in pt.iter().zip(&en) {
        assert_eq!(
            replay_lesson(p),
            replay_lesson(e),
            "{} and {} must run the same commands",
            p.display(),
            e.display()
        );
    }
}
