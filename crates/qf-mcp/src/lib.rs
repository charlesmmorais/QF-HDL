//! # qf-mcp — QF-HDL for AI agents
//!
//! A [Model Context Protocol](https://modelcontextprotocol.io) server over
//! stdio: newline-delimited JSON-RPC 2.0, one message per line. It exposes
//! the toolchain as read-only tools (check, run, build with verification,
//! reproduce, explain, oracle, OpenQASM import/export) and the diagnostic
//! catalog as a resource.
//!
//! The server is synchronous and stateless between requests; logging goes to
//! stderr only, as the transport requires.

mod tools;

use std::io::{BufRead, Write};

use serde_json::{Value, json};

/// Protocol revisions this server implements, newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "QF-HDL describes quantum programs together with the physical fabric they run on and a \
contract (require/prefer) the synthesized plan must satisfy. Typical workflow: qfhdl_check the source and fix every \
error (qfhdl_explain gives the rule behind a code); qfhdl_run to simulate a module; qfhdl_build to synthesize a \
deployment and verify it independently. Report quality labels exactly as returned: `optimal` holds only within its \
stated scope, and `best_found` or `no_plan_found` are not proofs.";

const CATALOG_URI: &str = "qfhdl://diagnostics";

// JSON-RPC error codes.
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

fn error(id: &Value, code: i64, message: impl Into<String>) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } })
}

fn result(id: &Value, r: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": r })
}

/// Handle one incoming message; returns the response, if any.
pub fn handle(msg: &Value) -> Option<Value> {
    let Some(obj) = msg.as_object() else {
        return Some(error(
            &Value::Null,
            INVALID_REQUEST,
            "expected a JSON-RPC object (batches are not supported)",
        ));
    };
    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        // A response to a server request (we send none) or malformed input.
        return id.map(|id| error(&id, INVALID_REQUEST, "missing `method`"));
    };
    // Notifications get no response.
    let id = id?;
    let params = obj.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => {
            let requested = params["protocolVersion"].as_str().unwrap_or_default();
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|v| **v == requested)
                .copied()
                .unwrap_or(PROTOCOL_VERSIONS[0]);
            result(
                &id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false }, "resources": { "listChanged": false, "subscribe": false } },
                    "serverInfo": { "name": "qf-hdl", "title": "QF-HDL", "version": qf_api::VERSION },
                    "instructions": INSTRUCTIONS,
                }),
            )
        }
        "ping" => result(&id, json!({})),
        "tools/list" => result(&id, tools::catalog()),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(&id, INVALID_PARAMS, "missing tool `name`"));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match tools::call(name, &arguments) {
                None => error(&id, INVALID_PARAMS, format!("unknown tool `{name}`")),
                Some(Ok(v)) => result(&id, tool_result(v, false)),
                Some(Err(tools::ToolError(v))) => result(&id, tool_result(v, true)),
            }
        }
        "resources/list" => result(
            &id,
            json!({ "resources": [{
                "uri": CATALOG_URI,
                "name": "diagnostics",
                "title": "QF-HDL diagnostic catalog",
                "description": "Every diagnostic code with its title, origin in the manuscript and explanation.",
                "mimeType": "application/json",
            }] }),
        ),
        "resources/read" => match params["uri"].as_str() {
            Some(CATALOG_URI) => result(
                &id,
                json!({ "contents": [{
                    "uri": CATALOG_URI,
                    "mimeType": "application/json",
                    "text": serde_json::to_string_pretty(&qf_api::catalog()).unwrap_or_default(),
                }] }),
            ),
            other => error(
                &id,
                -32002,
                format!("resource not found: {}", other.unwrap_or_default()),
            ),
        },
        other => error(
            &id,
            METHOD_NOT_FOUND,
            format!("method `{other}` is not supported"),
        ),
    })
}

fn tool_result(v: Value, is_error: bool) -> Value {
    let text = serde_json::to_string(&v).unwrap_or_default();
    let mut r = json!({ "content": [{ "type": "text", "text": text }], "isError": is_error });
    if v.is_object() {
        r["structuredContent"] = v;
    }
    r
}

/// Serve until the input closes.
pub fn serve(input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg),
            Err(e) => Some(error(
                &Value::Null,
                PARSE_ERROR,
                format!("parse error: {e}"),
            )),
        };
        if let Some(r) = response {
            serde_json::to_writer(&mut output, &r)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BELL: &str = "qfhdl 0.1;\nmodule Bell() -> bit[2] {\n    qubit a, b;\n    h a; cx a, b;\n    let r = measure [a, b];\n    discard a; discard b;\n    return r;\n}\n";

    fn call(name: &str, arguments: Value) -> Value {
        handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } })).unwrap()["result"].clone()
    }

    #[test]
    fn initialize_negotiates_the_version() {
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "0" } } })).unwrap();
        assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(r["result"]["serverInfo"]["name"], "qf-hdl");
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "1999-01-01" } })).unwrap();
        assert_eq!(r["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    }

    #[test]
    fn notifications_get_no_response_and_unknown_methods_an_error() {
        assert!(
            handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none()
        );
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 9, "method": "nope" })).unwrap();
        assert_eq!(r["error"]["code"], METHOD_NOT_FOUND);
        assert_eq!(
            handle(&json!([1])).unwrap()["error"]["code"],
            INVALID_REQUEST
        );
    }

    #[test]
    fn every_tool_is_listed_read_only_with_a_schema() {
        let r = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).unwrap();
        let tools = r["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 9);
        for t in tools {
            assert_eq!(t["inputSchema"]["type"], "object", "{t}");
            assert_eq!(t["annotations"]["readOnlyHint"], true);
            // Every listed tool dispatches.
            assert!(tools::call(t["name"].as_str().unwrap(), &json!({})).is_some());
        }
    }

    #[test]
    fn tools_return_structured_results_and_tool_errors() {
        let r = call(
            "qfhdl_run",
            json!({ "source": BELL, "shots": 100, "seed": 1 }),
        );
        assert_eq!(r["isError"], false);
        assert_eq!(
            r["structuredContent"]["exact"]["outcomes"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let parsed: Value =
            serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(parsed, r["structuredContent"]);

        let bad = call(
            "qfhdl_run",
            json!({ "source": "qfhdl 0.1;\nmodule M() { qubit q; }\n" }),
        );
        assert_eq!(bad["isError"], true);
        assert_eq!(bad["structuredContent"]["kind"], "diagnostics");

        let missing = call("qfhdl_check", json!({}));
        assert_eq!(missing["isError"], true);
        assert_eq!(missing["structuredContent"]["kind"], "invalid");

        let unknown = handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "rm_rf" } })).unwrap();
        assert_eq!(unknown["error"]["code"], INVALID_PARAMS);
    }

    #[test]
    fn build_summary_and_resource() {
        let src = format!(
            "{BELL}\nfabric L {{ sites 2; connect 0 <-> 1; native {{ h, cx, measure }}; }}\ndeploy Bell on L {{ prefer minimize two_qubit_gates; }}\n"
        );
        let r = call("qfhdl_build", json!({ "source": src, "include_qfc": true }));
        assert_eq!(r["isError"], false, "{r}");
        let s = &r["structuredContent"];
        assert_eq!(s["verification"]["verdict"], "verified");
        assert_eq!(s["plan"]["metrics"]["two_qubit_gates"], 1);
        assert_eq!(s["qfc"]["schema"], "qf.qfc.v1");
        let res = handle(&json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/read", "params": { "uri": CATALOG_URI } })).unwrap();
        assert!(
            res["result"]["contents"][0]["text"]
                .as_str()
                .unwrap()
                .contains("E1005")
        );
    }

    #[test]
    fn strict_export_refuses_an_undecided_plan() {
        // No durations, so `require latency` is undecidable: inconclusive.
        let src = format!(
            "{BELL}\nfabric L {{ sites 2; connect 0 <-> 1; native {{ h, cx, measure }}; }}\ndeploy Bell on L {{ require latency <= 2us; }}\n"
        );
        let lenient = call(
            "qfhdl_export_openqasm",
            json!({ "source": src, "physical": true }),
        );
        assert_eq!(lenient["isError"], false, "{lenient}");
        let strict = call(
            "qfhdl_export_openqasm",
            json!({ "source": src, "physical": true, "require_verified": true }),
        );
        assert_eq!(strict["isError"], true, "{strict}");
        let e = &strict["structuredContent"];
        assert_eq!(e["kind"], "not_verified");
        assert_eq!(e["undecided"][0]["check"], "require latency <= 2us");
        let logical = call(
            "qfhdl_export_openqasm",
            json!({ "source": BELL, "require_verified": true }),
        );
        assert_eq!(logical["structuredContent"]["kind"], "invalid");
    }

    #[test]
    fn serve_speaks_newline_delimited_json() {
        let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\nnot json\n\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n";
        let mut out = Vec::new();
        serve(&input[..], &mut out).unwrap();
        let lines: Vec<Value> = String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["result"], json!({}));
        assert_eq!(lines[1]["error"]["code"], PARSE_ERROR);
    }
}
