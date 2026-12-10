//! Golden contract between the engine and the Studio.
//!
//! The Studio validates every engine response against its runtime schemas
//! (`studio/src/engine/schemas.ts`), and its tests and web preview replay these
//! fixtures. This test fails when the engine's output changes, so the change
//! is reviewed together with the frontend. Regenerate with
//! `QF_UPDATE_FIXTURES=1 cargo test -p qf-api --test studio_contract`.

use std::path::PathBuf;

use qf_api::{BuildOptions, Document, RunConfig};
use serde_json::{Value, json};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(example: &str, module: &str, args: &[u64], with_build: bool) -> Value {
    let source = std::fs::read_to_string(root().join("examples").join(example))
        .unwrap()
        .replace("\r\n", "\n");
    let doc = Document::new(example, source.clone());
    let cfg = RunConfig {
        shots: 1024,
        record_steps: true,
        ..RunConfig::default()
    };
    let mut v = json!({
        "source": source,
        "analysis": doc.analysis(),
        "elaborate": doc.elaborate(module, args).unwrap(),
        "run": doc.run(module, args, &cfg).unwrap(),
    });
    if with_build {
        let b = doc.build(None, &BuildOptions::default()).unwrap();
        let fabric = b.synthesis.fabric.clone();
        v["build"] = serde_json::to_value(&b).unwrap();
        v["fabric"] = serde_json::to_value(doc.fabric(&fabric).unwrap()).unwrap();
    }
    v
}

fn check(name: &str, v: &Value) {
    let path = root()
        .join("studio/src/engine/fixtures")
        .join(format!("{name}.json"));
    let text = serde_json::to_string_pretty(v).unwrap() + "\n";
    if std::env::var_os("QF_UPDATE_FIXTURES").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing {}; regenerate with QF_UPDATE_FIXTURES=1",
            path.display()
        )
    });
    let recorded: Value = serde_json::from_str(&recorded).unwrap();
    assert!(
        recorded == *v,
        "{name}: engine output changed; review and regenerate with QF_UPDATE_FIXTURES=1"
    );
}

#[test]
fn bell_adaptive() {
    check(
        "bell-adaptive",
        &fixture("bell-adaptive.qfhdl", "Bell", &[], true),
    );
}

#[test]
fn ghz() {
    check("ghz", &fixture("ghz.qfhdl", "GHZ", &[3], true));
}

#[test]
fn reset_by_feedback() {
    check(
        "reset-by-feedback",
        &fixture("reset-by-feedback.qfhdl", "ResetByFeedback", &[], false),
    );
}
