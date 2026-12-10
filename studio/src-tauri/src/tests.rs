//! End-to-end IPC tests on Tauri's mock runtime: each engine command is
//! invoked with the exact JSON body the frontend sends (`src/engine/tauri.ts`),
//! so argument names, async workers and error bodies are all exercised.

use std::sync::Arc;

use serde_json::{Value, json};
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{WebviewWindow, WebviewWindowBuilder};

// The command functions (and their generated IPC glue) live in the parent.
use super::*;

const BELL: &str = include_str!("../../../examples/bell-adaptive.qfhdl");

fn window() -> WebviewWindow<tauri::test::MockRuntime> {
    let app = mock_builder()
        .manage(Arc::new(Cache::default()))
        .invoke_handler(commands![])
        .build(mock_context(noop_assets()))
        .expect("mock app");
    WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock window")
}

/// The origin of the bundled frontend, as each platform's webview reports it.
/// The ACL only lets local origins call app commands, so a request from the
/// other platform's origin would be rejected as remote.
fn local_origin() -> tauri::Url {
    let origin = if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    origin.parse().expect("valid origin")
}

fn invoke(
    w: &WebviewWindow<tauri::test::MockRuntime>,
    cmd: &str,
    body: Value,
) -> Result<Value, Value> {
    get_ipc_response(
        w,
        InvokeRequest {
            cmd: cmd.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: local_origin(),
            body: tauri::ipc::InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|b| b.deserialize::<Value>().expect("json response"))
}

#[test]
fn engine_commands_round_trip() {
    let w = window();
    let source = BELL.replace("\r\n", "\n");

    let info = invoke(&w, "engine_info", json!({})).unwrap();
    assert_eq!(info["kind"], "native");

    let analysis = invoke(&w, "analyze", json!({ "source": source })).unwrap();
    assert_eq!(analysis["check"]["schema"], "qf.check.v1");
    assert_eq!(analysis["check"]["ok"], true);
    assert_eq!(analysis["check"]["deploys"][0]["id"], "Bell@AdaptiveLine");

    // Hover describes names (here the qubit `a` in `h a;`), not keywords.
    let offset = source.find("h a;").unwrap() + 2;
    let hover = invoke(&w, "hover", json!({ "source": source, "offset": offset })).unwrap();
    assert!(
        hover["text"].as_str().is_some_and(|t| !t.is_empty()),
        "hover: {hover}"
    );

    let config = json!({ "shots": 256, "seed": 7, "record_steps": true });
    let run = invoke(
        &w,
        "simulate",
        json!({ "source": source, "module": "Bell", "args": [], "config": config }),
    )
    .unwrap();
    assert_eq!(run["schema"], "qf.run.v1");
    let total: u64 = run["counts"]
        .as_object()
        .unwrap()
        .values()
        .map(|v| v.as_u64().unwrap())
        .sum();
    assert_eq!(total, 256);

    let circuit = invoke(
        &w,
        "elaborate",
        json!({ "source": source, "module": "Bell", "args": [] }),
    )
    .unwrap();
    assert_eq!(circuit["schema"], "qf.circuit.v1");

    let build = invoke(&w, "build", json!({ "source": source, "deploy": null })).unwrap();
    assert_eq!(build["verification"]["verdict"], "verified");
    let fabric = invoke(
        &w,
        "fabric",
        json!({ "source": source, "name": build["synthesis"]["fabric"] }),
    )
    .unwrap();
    assert_eq!(fabric["fabric"]["sites"], 4);

    let qfc = invoke(&w, "qfc_text", json!({ "qfc": build["qfc"] })).unwrap();
    assert!(qfc.as_str().unwrap().contains("\"qf.qfc.v1\""));

    let target = json!({ "kind": "physical", "deploy": "Bell@AdaptiveLine" });
    let exported = invoke(
        &w,
        "export_openqasm",
        json!({ "source": source, "target": target }),
    )
    .unwrap();
    assert!(exported["text"].as_str().unwrap().starts_with("OPENQASM 3"));
}

#[test]
fn errors_are_structured() {
    let w = window();
    // An unknown module is a source-level problem: it comes back as diagnostics.
    let err = invoke(
        &w,
        "elaborate",
        json!({ "source": BELL, "module": "Nope", "args": [] }),
    )
    .unwrap_err();
    assert_eq!(err["schema"], "qf.error.v1");
    assert_eq!(err["kind"], "diagnostics");
    assert!(!err["diagnostics"].as_array().unwrap().is_empty());

    let missing = invoke(&w, "fabric", json!({ "source": BELL, "name": "Nope" })).unwrap_err();
    assert_eq!(missing["kind"], "not_found");
    assert_eq!(missing["candidates"][0], "AdaptiveLine");

    let explained = invoke(&w, "explain", json!({ "code": "E1005" })).unwrap();
    assert_eq!(explained["code"], "E1005");

    let bad = invoke(
        &w,
        "simulate",
        json!({ "source": BELL, "module": "Bell", "args": [], "config": { "shots": "many" } }),
    )
    .unwrap_err();
    assert_eq!(bad["kind"], "internal");
}

#[test]
fn openqasm_import_produces_checked_source() {
    let w = window();
    let qasm = "OPENQASM 3.0;\ninclude \"stdgates.inc\";\nqubit[2] q;\nbit[2] c;\nh q[0];\ncx q[0], q[1];\nc = measure q;\n";
    let r = invoke(
        &w,
        "import_openqasm",
        json!({ "text": qasm, "module": "Imported" }),
    )
    .unwrap();
    assert_eq!(r["schema"], "qf.import.v1");
    assert!(r["source"].as_str().unwrap().contains("module Imported"));
}
