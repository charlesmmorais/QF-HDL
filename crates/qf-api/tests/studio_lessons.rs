//! The Studio's Learn mode, checked by the engine it relies on.
//!
//! `studio/src/learn/lessons.json` describes each exercise; the Studio grades
//! a student's answer with the same expectations. This test proves that every
//! reference solution passes and every starter does not, so a lesson can never
//! be unsolvable or already solved.

use std::path::PathBuf;

use qf_api::{BuildOptions, Document, RunConfig};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Expect {
    Distribution {
        outcomes: std::collections::BTreeMap<String, f64>,
    },
    Clean,
    Verified {
        requirement: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Lesson {
    id: String,
    module: String,
    args: Vec<u64>,
    expect: Expect,
    must_contain: Vec<String>,
}

const TOLERANCE: f64 = 1e-9;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../studio/src/learn")
}

/// `Ok(())` if `source` satisfies the lesson, else why not.
fn grade(lesson: &Lesson, source: &str) -> Result<(), String> {
    for needle in &lesson.must_contain {
        if !source.contains(needle.as_str()) {
            return Err(format!("missing `{needle}`"));
        }
    }
    let doc = Document::new(format!("{}.qfhdl", lesson.id), source);
    if doc.has_errors() {
        return Err(format!("{} diagnostic error(s)", doc.check().errors));
    }
    match &lesson.expect {
        Expect::Clean => Ok(()),
        Expect::Distribution { outcomes } => {
            let cfg = RunConfig {
                shots: 16,
                ..RunConfig::default()
            };
            let run = doc
                .run(&lesson.module, &lesson.args, &cfg)
                .map_err(|e| e.to_string())?;
            let exact = run.exact.ok_or("no exact distribution")?;
            for (key, p) in &exact.outcomes {
                let want = outcomes.get(key).copied().unwrap_or(0.0);
                if (p - want).abs() > TOLERANCE {
                    return Err(format!("P({key}) = {p}, expected {want}"));
                }
            }
            for (key, want) in outcomes {
                if !exact.outcomes.iter().any(|(k, _)| k == key) && *want > TOLERANCE {
                    return Err(format!("outcome {key} never occurs"));
                }
            }
            Ok(())
        }
        Expect::Verified { requirement } => {
            let build = doc
                .build(None, &BuildOptions::default())
                .map_err(|e| e.to_string())?;
            let verdict = build.verification.as_ref().map(|v| v.verdict);
            if verdict != Some(qf_api::Verdict::Verified) {
                return Err(format!("verdict {verdict:?}"));
            }
            let plan = build.synthesis.plan.as_ref().ok_or("no plan")?;
            let ok = plan
                .candidate
                .requirements
                .iter()
                .any(|r| r.text == *requirement && r.truth == qf_api::Truth::True);
            if ok {
                Ok(())
            } else {
                Err(format!("requirement `{requirement}` not satisfied"))
            }
        }
    }
}

#[test]
fn every_lesson_is_solvable_and_not_presolved() {
    let manifest = std::fs::read_to_string(dir().join("lessons.json")).unwrap();
    let lessons: Vec<Lesson> = serde_json::from_str(&manifest).unwrap();
    assert_eq!(lessons.len(), 7);
    for lesson in &lessons {
        let read = |kind: &str| {
            std::fs::read_to_string(dir().join(format!("lessons/{}.{kind}.qfhdl", lesson.id)))
                .unwrap()
                .replace("\r\n", "\n")
        };
        if let Err(why) = grade(lesson, &read("solution")) {
            panic!("lesson `{}`: the solution fails: {why}", lesson.id);
        }
        assert!(
            grade(lesson, &read("start")).is_err(),
            "lesson `{}`: the starter already passes",
            lesson.id
        );
    }
}
