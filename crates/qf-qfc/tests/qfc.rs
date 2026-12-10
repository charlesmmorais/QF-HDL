//! Sealing, integrity checks and strict reading of QFC documents.

use qf_qfc::{QfcError, digest_json, open, parse_strict, seal, sha256_hex, to_pretty};
use serde_json::{Map, Value, json};

fn sample() -> Map<String, Value> {
    let Value::Object(m) = json!({
        "tool": { "name": "qf-hdl", "version": "0.1.0" },
        "source": { "sha256": sha256_hex(b"qfhdl 0.1;\n"), "bytes": 11 },
        "units": { "time": "ps" },
        "plan": { "two_qubit_gates": 3, "latency": 1_250_000, "risk": 0.0123 },
        "seed": 42
    }) else {
        unreachable!()
    };
    m
}

#[test]
fn sha256_known_answer() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn seal_then_open_round_trips_through_text() {
    let sealed = seal(sample()).unwrap();
    let text = to_pretty(&sealed).unwrap();
    let opened = open(&text).unwrap();
    assert_eq!(opened, sealed);
    assert_eq!(opened["schema"], "qf.qfc.v1");
    assert_eq!(opened["hash"]["value"].as_str().unwrap().len(), 64);
}

#[test]
fn hash_is_independent_of_member_order_and_whitespace() {
    let a = seal(sample()).unwrap();
    let mut reversed: Map<String, Value> = sample().into_iter().rev().collect();
    reversed.insert(
        "plan".into(),
        json!({ "risk": 0.0123, "latency": 1_250_000, "two_qubit_gates": 3 }),
    );
    let b = seal(reversed).unwrap();
    assert_eq!(a["hash"], b["hash"]);
    let compact = serde_json::to_string(&b).unwrap();
    assert!(open(&compact).is_ok());
}

#[test]
fn any_change_is_detected() {
    let sealed = seal(sample()).unwrap();
    let text = serde_json::to_string(&sealed)
        .unwrap()
        .replace("1250000", "1250001");
    assert!(matches!(open(&text), Err(QfcError::Mismatch { .. })));
}

#[test]
fn duplicate_members_are_rejected() {
    assert_eq!(
        parse_strict(r#"{"a":1,"b":{"c":1,"c":2}}"#),
        Err(QfcError::Duplicate("c".into()))
    );
}

#[test]
fn wrong_schema_and_missing_hash_are_rejected() {
    assert!(matches!(
        open(r#"{"schema":"other"}"#),
        Err(QfcError::Schema(_))
    ));
    assert_eq!(
        open(r#"{"schema":"qf.qfc.v1"}"#),
        Err(QfcError::MissingHash)
    );
    assert_eq!(open("[1]"), Err(QfcError::NotObject));
}

#[test]
fn digests_are_canonical() {
    assert_eq!(
        digest_json(&json!({"b": 1, "a": [1.0, 2.5]})).unwrap(),
        digest_json(&json!({"a": [1, 2.5], "b": 1})).unwrap()
    );
}
