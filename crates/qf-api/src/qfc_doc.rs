//! Assembly of the QFC configuration file (manuscript §7.3).
//!
//! Every input that determines the plan is recorded by digest or by value,
//! and nothing that varies between runs (time, host, paths) is: building the
//! same source with the same tool version yields a byte-identical file.

use qf_compile::{Plan, Synthesis};
use qf_fabric::Fabric;
use serde_json::{Map, Value, json};

use crate::ApiError;
use crate::document::{BuildOptions, DeployInfo};

pub(crate) struct Inputs<'a> {
    pub source_name: &'a str,
    pub source: &'a str,
    pub deploy: &'a DeployInfo,
    pub contract_text: &'a str,
    pub fabric: &'a Fabric,
    pub synthesis: &'a Synthesis,
    pub plan: &'a Plan,
    pub verification: &'a qf_verify::Report,
    pub options: &'a BuildOptions,
}

fn value<T: serde::Serialize>(what: &str, v: &T) -> Result<Value, ApiError> {
    serde_json::to_value(v).map_err(|e| ApiError::Qfc {
        message: format!("cannot record `{what}`: {e}"),
    })
}

fn digest(what: &str, v: &Value) -> Result<String, ApiError> {
    qf_qfc::digest_json(v).map_err(|e| ApiError::Qfc {
        message: format!("cannot hash `{what}`: {e}"),
    })
}

pub(crate) fn assemble(i: &Inputs<'_>) -> Result<Value, ApiError> {
    let fabric = value("fabric", i.fabric)?;
    let logical = value("ir", &i.synthesis.logical)?;
    let mut doc = Map::new();
    doc.insert(
        "tool".into(),
        json!({
            "name": crate::TOOL,
            "version": crate::VERSION,
            "language": qf_semantics::LANGUAGE_VERSION,
            "api": crate::schema::API,
        }),
    );
    doc.insert(
        "source".into(),
        json!({
            "name": i.source_name,
            "sha256": qf_qfc::sha256_hex(i.source.as_bytes()),
            "bytes": i.source.len(),
        }),
    );
    doc.insert(
        "deploy".into(),
        json!({
            "id": i.deploy.id,
            "module": i.deploy.module,
            "generic_args": i.deploy.generic_args,
            "fabric": i.deploy.fabric,
            "contract": i.contract_text,
        }),
    );
    doc.insert("fabric".into(), json!({ "name": i.fabric.name, "sha256": digest("fabric", &fabric)?, "definition": fabric }));
    doc.insert("ir".into(), json!({ "sha256": digest("ir", &logical)? }));
    doc.insert("options".into(), value("options", i.options)?);
    doc.insert(
        "units".into(),
        json!({
            "time": "ps",
            "risk": "sum of -ln(1 - error) over operations",
        }),
    );
    doc.insert("plan".into(), value("plan", i.plan)?);
    doc.insert("quality".into(), value("quality", &i.synthesis.quality)?);
    doc.insert(
        "lower_bounds".into(),
        value("lower_bounds", &i.synthesis.lower_bounds)?,
    );
    doc.insert(
        "exploration".into(),
        value("exploration", &i.synthesis.exploration)?,
    );
    doc.insert(
        "objectives".into(),
        value("objectives", &i.synthesis.objectives)?,
    );
    doc.insert(
        "verification".into(),
        value("verification", i.verification)?,
    );
    qf_qfc::seal(doc).map_err(|e| ApiError::Qfc {
        message: e.to_string(),
    })
}
