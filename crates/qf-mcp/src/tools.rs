//! Tool catalog and execution.
//!
//! Every tool is read-only and closed-world: it takes QF-HDL or OpenQASM
//! source as text, never a path, so an agent cannot use the server to read
//! or write files. Results are the versioned `qf-api` values.

use qf_api::{BuildOptions, Document, ExportOptions, ExportTarget, RunConfig};
use serde::Deserialize;
use serde_json::{Value, json};

/// A tool failure reported to the model (`isError: true`), not a protocol error.
pub struct ToolError(pub Value);

type ToolResult = Result<Value, ToolError>;

fn api(e: qf_api::ApiError) -> ToolError {
    ToolError(e.to_json())
}

fn args<T: for<'de> Deserialize<'de>>(v: &Value) -> Result<T, ToolError> {
    serde_json::from_value(v.clone()).map_err(|e| {
        ToolError(json!({ "schema": qf_api::schema::ERROR, "kind": "invalid", "message": format!("invalid arguments: {e}") }))
    })
}

fn to_value<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

const SOURCE: &str = "Complete QF-HDL source text (starts with `qfhdl 0.1;`).";

/// `tools/list` entries.
pub fn catalog() -> Value {
    let read_only = json!({ "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false });
    let tools = vec![
        json!({
            "name": "qfhdl_check",
            "title": "Check QF-HDL source",
            "description": "Parse and statically check QF-HDL source: linear qubit ownership, effects, fabrics and deployments. Returns every diagnostic with code, position, explanation title and suggested fixes, plus the declared modules, fabrics and deployments. Run this first and fix errors before other tools.",
            "inputSchema": { "type": "object", "properties": { "source": { "type": "string", "description": SOURCE } }, "required": ["source"] },
        }),
        json!({
            "name": "qfhdl_circuit",
            "title": "Elaborate a module",
            "description": "Elaborate one module instance into its logical circuit (generics resolved, unitaries inlined) and list its effects.",
            "inputSchema": instance_schema(&[]),
        }),
        json!({
            "name": "qfhdl_run",
            "title": "Simulate a module",
            "description": "Simulate a module on the ideal simulator. Returns the exact outcome distribution when tractable and seeded sampled counts (reproducible: same seed, same counts).",
            "inputSchema": instance_schema(&[
                ("shots", json!({ "type": "integer", "minimum": 0, "maximum": 1_000_000, "default": 1024 })),
                ("seed", json!({ "type": "integer", "minimum": 0, "description": "Sampler seed." })),
            ]),
        }),
        json!({
            "name": "qfhdl_build",
            "title": "Synthesize and verify a deployment",
            "description": "Synthesize a `deploy` declaration against its fabric under its contract (require/prefer), then re-check the chosen plan with the independent verifier. Returns the quality label (optimal within a stated scope, best found, inconclusive, proven infeasible or no plan found), metrics, routing strategies, requirement truth values and the verification verdict. Set include_qfc to also receive the sealed, reproducible QFC document.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source": { "type": "string", "description": SOURCE },
                    "deploy": { "type": "string", "description": "`Module@Fabric` or module name; optional when the file has one deployment." },
                    "include_plan": { "type": "boolean", "default": false, "description": "Include the full physical circuit and schedule." },
                    "include_qfc": { "type": "boolean", "default": false, "description": "Include the sealed QFC document." },
                },
                "required": ["source"],
            },
        }),
        json!({
            "name": "qfhdl_reproduce",
            "title": "Reproduce a QFC",
            "description": "Check a QFC document's integrity, rebuild it from the given source and report whether the result is byte-identical, and which sections differ if not.",
            "inputSchema": { "type": "object", "properties": { "source": { "type": "string", "description": SOURCE }, "qfc": { "type": "string", "description": "QFC document text." } }, "required": ["source", "qfc"] },
        }),
        json!({
            "name": "qfhdl_explain",
            "title": "Explain a diagnostic code",
            "description": "Explain a QF-HDL diagnostic code such as E1005, with the manuscript rule it comes from.",
            "inputSchema": { "type": "object", "properties": { "code": { "type": "string", "pattern": "^[EeWw][0-9]{4}$" } }, "required": ["code"] },
        }),
        json!({
            "name": "qfhdl_oracle",
            "title": "Exact CX oracle",
            "description": "Exact minimum number of CX gates to implement CX(control → target) on a line of nearest-neighbour qubits (breadth-first search over GF(2) linear maps; up to 8 qubits, within a bounded search budget).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "qubits": { "type": "integer", "minimum": 2, "maximum": 8 },
                    "control": { "type": "integer", "minimum": 0 },
                    "target": { "type": "integer", "minimum": 0 },
                    "restore_layout": { "type": "boolean", "default": true },
                },
                "required": ["qubits", "control", "target"],
            },
        }),
        json!({
            "name": "qfhdl_import_openqasm",
            "title": "Import OpenQASM",
            "description": "Translate an OpenQASM 3.0 or 2.0 program into QF-HDL source. The generated source is checked before it is returned. Constructs without a QF-HDL equivalent are rejected with the line and a hint; harmless changes are listed in the report.",
            "inputSchema": { "type": "object", "properties": { "openqasm": { "type": "string" }, "module": { "type": "string", "default": "Imported" } }, "required": ["openqasm"] },
        }),
        json!({
            "name": "qfhdl_export_openqasm",
            "title": "Export OpenQASM 3",
            "description": "Export a module's logical circuit, or a deployment's physical plan (operands are fabric sites), to OpenQASM 3.0, with a report of anything that OpenQASM cannot express.",
            "inputSchema": instance_schema(&[
                ("physical", json!({ "type": "boolean", "default": false, "description": "Export the physical plan instead of the logical circuit." })),
                ("deploy", json!({ "type": "string", "description": "Deployment for a physical export." })),
                ("require_verified", json!({ "type": "boolean", "default": false, "description": "Physical export only: refuse a plan the independent verifier could not decide (inconclusive), not only a refuted one." })),
            ]),
        }),
    ];
    let tools: Vec<Value> = tools
        .into_iter()
        .map(|mut t| {
            t["annotations"] = read_only.clone();
            t
        })
        .collect();
    json!({ "tools": tools })
}

fn instance_schema(extra: &[(&str, Value)]) -> Value {
    let mut props = serde_json::Map::new();
    props.insert(
        "source".into(),
        json!({ "type": "string", "description": SOURCE }),
    );
    props.insert("module".into(), json!({ "type": "string", "description": "Module name; optional when the file declares one module." }));
    props.insert("args".into(), json!({ "type": "array", "items": { "type": "integer", "minimum": 0 }, "description": "Generic arguments, e.g. [4] for GHZ<4>." }));
    for (k, v) in extra {
        props.insert((*k).into(), v.clone());
    }
    json!({ "type": "object", "properties": props, "required": ["source"] })
}

#[derive(Deserialize)]
struct Instance {
    source: String,
    module: Option<String>,
    #[serde(default)]
    args: Vec<u64>,
}

fn document(source: &str) -> Document {
    Document::new("input.qf", source)
}

fn module(doc: &Document, m: &Option<String>) -> Result<String, ToolError> {
    if let Some(m) = m {
        return Ok(m.clone());
    }
    match doc.modules().as_slice() {
        [one] => Ok((*one).to_owned()),
        all => Err(api(qf_api::ApiError::NotFound {
            what: "pass `module`: the source does not declare exactly one module".into(),
            candidates: all.iter().map(|s| (*s).to_owned()).collect(),
        })),
    }
}

/// Run one tool. `None` means the tool does not exist.
pub fn call(name: &str, a: &Value) -> Option<ToolResult> {
    Some(match name {
        "qfhdl_check" => check(a),
        "qfhdl_circuit" => circuit(a),
        "qfhdl_run" => run(a),
        "qfhdl_build" => build(a),
        "qfhdl_reproduce" => reproduce(a),
        "qfhdl_explain" => explain(a),
        "qfhdl_oracle" => oracle(a),
        "qfhdl_import_openqasm" => import(a),
        "qfhdl_export_openqasm" => export(a),
        _ => return None,
    })
}

fn check(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        source: String,
    }
    let a: A = args(a)?;
    Ok(to_value(&document(&a.source).check()))
}

fn circuit(a: &Value) -> ToolResult {
    let a: Instance = args(a)?;
    let doc = document(&a.source);
    let m = module(&doc, &a.module)?;
    doc.elaborate(&m, &a.args)
        .map(|r| to_value(&r))
        .map_err(api)
}

fn run(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        #[serde(flatten)]
        inst: Instance,
        shots: Option<u64>,
        seed: Option<u64>,
    }
    let a: A = args(a)?;
    let doc = document(&a.inst.source);
    let m = module(&doc, &a.inst.module)?;
    let d = RunConfig::default();
    let cfg = RunConfig {
        shots: a.shots.unwrap_or(d.shots).min(1_000_000),
        seed: a.seed.unwrap_or(d.seed),
        ..d
    };
    doc.run(&m, &a.inst.args, &cfg)
        .map(|r| to_value(&r))
        .map_err(api)
}

fn build(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        source: String,
        deploy: Option<String>,
        #[serde(default)]
        include_plan: bool,
        #[serde(default)]
        include_qfc: bool,
    }
    let a: A = args(a)?;
    let r = document(&a.source)
        .build(a.deploy.as_deref(), &BuildOptions::default())
        .map_err(api)?;
    let full = to_value(&r);
    let syn = &full["synthesis"];
    let plan = &syn["plan"];
    let mut out = json!({
        "schema": "qf.build.summary.v1",
        "deploy": full["deploy"],
        "quality": syn["quality"],
        "lower_bounds": syn["lower_bounds"],
        "exploration": syn["exploration"],
        "warnings": full["warnings"],
        "plan": if plan.is_null() { Value::Null } else { json!({
            "policy": plan["candidate"]["policy_label"],
            "initial_map": plan["initial_map"],
            "final_map": plan["final_map"],
            "metrics": plan["candidate"]["metrics"],
            "requirements": plan["candidate"]["requirements"],
            "strategies": plan["strategies"],
        }) },
        "pareto": syn["pareto"].as_array().map(|p| p.iter().map(|c| json!({ "policy": c["policy_label"], "metrics": c["metrics"] })).collect::<Vec<_>>()),
        "verification": full["verification"].get("verdict").map(|v| json!({
            "verdict": v,
            "failed_checks": full["verification"]["checks"].as_array().map(|cs| cs.iter().filter(|c| c["status"] != "pass").cloned().collect::<Vec<_>>()),
            "assumptions": full["verification"]["assumptions"],
            "method": full["verification"]["method"],
        })),
    });
    if a.include_plan {
        out["plan_detail"] = plan.clone();
    }
    if a.include_qfc {
        out["qfc"] = full["qfc"].clone();
    }
    Ok(out)
}

fn reproduce(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        source: String,
        qfc: String,
    }
    let a: A = args(a)?;
    document(&a.source)
        .reproduce(&a.qfc)
        .map(|r| to_value(&r))
        .map_err(api)
}

fn explain(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        code: String,
    }
    let a: A = args(a)?;
    qf_api::explain(&a.code).map(|r| to_value(&r)).map_err(api)
}

fn oracle(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        qubits: usize,
        control: usize,
        target: usize,
        #[serde(default = "yes")]
        restore_layout: bool,
    }
    fn yes() -> bool {
        true
    }
    let a: A = args(a)?;
    qf_api::oracle_line_cx(a.qubits, a.control, a.target, a.restore_layout)
        .map(|r| to_value(&r))
        .map_err(api)
}

fn import(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        openqasm: String,
        module: Option<String>,
    }
    let a: A = args(a)?;
    qf_api::import_openqasm(&a.openqasm, a.module.as_deref().unwrap_or("Imported"))
        .map(|r| to_value(&r))
        .map_err(api)
}

fn export(a: &Value) -> ToolResult {
    #[derive(Deserialize)]
    struct A {
        #[serde(flatten)]
        inst: Instance,
        #[serde(default)]
        physical: bool,
        deploy: Option<String>,
        #[serde(default)]
        require_verified: bool,
    }
    let a: A = args(a)?;
    let doc = document(&a.inst.source);
    if a.require_verified && !(a.physical || a.deploy.is_some()) {
        return Err(api(qf_api::ApiError::Invalid {
            message: "`require_verified` applies to a physical export".into(),
        }));
    }
    let target = if a.physical || a.deploy.is_some() {
        ExportTarget::Physical {
            deploy: a.deploy,
            require_verified: a.require_verified,
        }
    } else {
        ExportTarget::Logical {
            module: module(&doc, &a.inst.module)?,
            generic_args: a.inst.args,
        }
    };
    doc.export_openqasm(&target, &ExportOptions::default())
        .map(|t| to_value(&t))
        .map_err(api)
}
