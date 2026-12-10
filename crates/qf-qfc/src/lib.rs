//! # qf-qfc — QF-HDL configuration files
//!
//! A QFC file records a synthesis result so that it can be reproduced and
//! audited (manuscript §7.3): source, IR and fabric digests, tool version,
//! plan, schedule, maps, estimates, verification level and limits.
//!
//! Presentation is ordinary JSON. Integrity uses canonical bytes: the
//! document *without* its `hash` member is canonicalized with JCS
//! (RFC 8785) and hashed with SHA-256 under a domain prefix:
//!
//! ```text
//! value = hex(SHA-256("qf.qfc.v1" ‖ 0x00 ‖ JCS(document ∖ {hash})))
//! ```
//!
//! Reading rejects duplicate member names, non-finite numbers and integers
//! outside ±(2⁵³ − 1), as RFC 8785 requires for interoperable input.

pub mod jcs;

use std::collections::HashSet;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

pub use jcs::{JcsError, canonicalize};

/// Schema identifier and hash domain.
pub const SCHEMA: &str = "qf.qfc.v1";
pub const HASH_ALGORITHM: &str = "sha-256";
pub const CANONICALIZATION: &str = "rfc8785";
/// Member excluded from the hash computation.
pub const HASH_MEMBER: &str = "hash";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QfcError {
    #[error("invalid JSON: {0}")]
    Parse(String),
    #[error("duplicate member name `{0}`")]
    Duplicate(String),
    #[error(transparent)]
    Canonical(#[from] JcsError),
    #[error("a QFC document must be a JSON object")]
    NotObject,
    #[error("unsupported schema `{0}` (expected `{SCHEMA}`)")]
    Schema(String),
    #[error("the document has no `hash` member")]
    MissingHash,
    #[error("unsupported hash parameters: {0}")]
    Unsupported(String),
    #[error("hash mismatch: recorded {recorded}, computed {computed}")]
    Mismatch { recorded: String, computed: String },
}

/// Lower-case hexadecimal SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 15) as usize] as char);
    }
    s
}

/// SHA-256 of the canonical form of a JSON value (for IR and fabric digests).
pub fn digest_json(v: &Value) -> Result<String, QfcError> {
    Ok(sha256_hex(canonicalize(v)?.as_bytes()))
}

fn document_digest(doc: &Map<String, Value>) -> Result<String, QfcError> {
    let mut body = doc.clone();
    body.remove(HASH_MEMBER);
    let canonical = canonicalize(&Value::Object(body))?;
    let mut h = Sha256::new();
    h.update(SCHEMA.as_bytes());
    h.update([0u8]);
    h.update(canonical.as_bytes());
    Ok(hex(&h.finalize()))
}

/// Seal a document: set `schema`, compute and insert the `hash` member.
pub fn seal(mut doc: Map<String, Value>) -> Result<Value, QfcError> {
    doc.insert("schema".into(), Value::String(SCHEMA.into()));
    let value = document_digest(&doc)?;
    doc.insert(
        HASH_MEMBER.into(),
        serde_json::json!({
            "algorithm": HASH_ALGORITHM,
            "canonicalization": CANONICALIZATION,
            "domain": SCHEMA,
            "excludes": HASH_MEMBER,
            "value": value,
        }),
    );
    Ok(Value::Object(doc))
}

/// Parse JSON strictly (duplicate member names are errors).
pub fn parse_strict(text: &str) -> Result<Value, QfcError> {
    let mut de = serde_json::Deserializer::from_str(text);
    let v = Strict::deserialize(&mut de).map_err(|e| {
        let msg = e.to_string();
        match msg.strip_prefix(DUPLICATE_PREFIX) {
            Some(rest) => {
                QfcError::Duplicate(rest.split('`').next().unwrap_or_default().to_owned())
            }
            None => QfcError::Parse(msg),
        }
    })?;
    de.end().map_err(|e| QfcError::Parse(e.to_string()))?;
    Ok(v.0)
}

/// Read a QFC file and check its integrity. Returns the document.
pub fn open(text: &str) -> Result<Value, QfcError> {
    let v = parse_strict(text)?;
    let Value::Object(doc) = &v else {
        return Err(QfcError::NotObject);
    };
    match doc.get("schema") {
        Some(Value::String(s)) if s == SCHEMA => {}
        other => {
            return Err(QfcError::Schema(
                other.map(Value::to_string).unwrap_or_default(),
            ));
        }
    }
    let hash = doc.get(HASH_MEMBER).ok_or(QfcError::MissingHash)?;
    for (k, want) in [
        ("algorithm", HASH_ALGORITHM),
        ("canonicalization", CANONICALIZATION),
        ("domain", SCHEMA),
    ] {
        if hash.get(k).and_then(Value::as_str) != Some(want) {
            return Err(QfcError::Unsupported(format!("`{k}` must be `{want}`")));
        }
    }
    let recorded = hash
        .get("value")
        .and_then(Value::as_str)
        .ok_or(QfcError::MissingHash)?
        .to_owned();
    let computed = document_digest(doc)?;
    if recorded != computed {
        return Err(QfcError::Mismatch { recorded, computed });
    }
    Ok(v)
}

/// Human-readable presentation (members in canonical order, indented).
pub fn to_pretty(v: &Value) -> Result<String, QfcError> {
    // Round-trip through the canonical form so presentation order is stable.
    let canonical: Value =
        serde_json::from_str(&canonicalize(v)?).map_err(|e| QfcError::Parse(e.to_string()))?;
    let mut s = serde_json::to_string_pretty(&sorted(canonical))
        .map_err(|e| QfcError::Parse(e.to_string()))?;
    s.push('\n');
    Ok(s)
}

fn sorted(v: Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut entries: Vec<(String, Value)> = m.into_iter().collect();
            entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            Value::Object(entries.into_iter().map(|(k, v)| (k, sorted(v))).collect())
        }
        Value::Array(a) => Value::Array(a.into_iter().map(sorted).collect()),
        other => other,
    }
}

// ── strict deserialization ──────────────────────────────────────────────────

const DUPLICATE_PREFIX: &str = "duplicate member `";

struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor).map(Strict)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(Value::from(v))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(Value::from(v))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        serde_json::Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("non-finite number"))
    }

    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(Strict(v)) = seq.next_element()? {
            out.push(v);
        }
        Ok(Value::Array(out))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) {
                return Err(de::Error::custom(format!("{DUPLICATE_PREFIX}{key}`")));
            }
            let Strict(v) = map.next_value()?;
            out.insert(key, v);
        }
        Ok(Value::Object(out))
    }
}
