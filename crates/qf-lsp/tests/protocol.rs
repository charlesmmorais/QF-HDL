//! A full session against the server over an in-memory connection.

use std::thread;
use std::time::Duration;

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use serde_json::{Value, json};

const URI: &str = "file:///work/bell.qf";

const LEAKY: &str = "qfhdl 0.1;
module Bell() -> bit[2] {
    qubit a, b;
    qubit tmp;
    h a;
    cx a, b;
    let r = measure [a, b];
    discard a;
    discard b;
    return r;
}
";

struct Client {
    conn: Connection,
    next: i32,
}

impl Client {
    fn recv(&self) -> Message {
        self.conn
            .receiver
            .recv_timeout(Duration::from_secs(30))
            .expect("server answered")
    }

    fn request(&mut self, method: &str, params: Value) -> Response {
        self.next += 1;
        let id = RequestId::from(self.next);
        self.conn
            .sender
            .send(Message::Request(Request::new(
                id.clone(),
                method.into(),
                params,
            )))
            .unwrap();
        loop {
            if let Message::Response(r) = self.recv() {
                assert_eq!(r.id, id);
                return r;
            }
        }
    }

    fn notify(&self, method: &str, params: Value) {
        self.conn
            .sender
            .send(Message::Notification(Notification::new(
                method.into(),
                params,
            )))
            .unwrap();
    }

    fn diagnostics(&self) -> Value {
        loop {
            if let Message::Notification(n) = self.recv() {
                if n.method == "textDocument/publishDiagnostics" {
                    return n.params;
                }
            }
        }
    }
}

fn pos(line: u32, character: u32) -> Value {
    json!({ "line": line, "character": character })
}

#[test]
fn editing_session() {
    let (server, client) = Connection::memory();
    let handle = thread::spawn(move || qf_lsp::run(&server).unwrap());
    let mut c = Client {
        conn: client,
        next: 0,
    };

    let init = c.request(
        "initialize",
        json!({ "capabilities": {}, "processId": null, "rootUri": null }),
    );
    let caps = &init.response_result.unwrap()["capabilities"];
    assert_eq!(caps["textDocumentSync"], 2, "incremental sync");
    assert_eq!(caps["hoverProvider"], true);
    c.notify("initialized", json!({}));

    // Open a file that leaks `tmp`: E1005 at line 3, with a quick fix.
    c.notify("textDocument/didOpen", json!({ "textDocument": { "uri": URI, "languageId": "qfhdl", "version": 1, "text": LEAKY } }));
    let d = c.diagnostics();
    assert_eq!(d["version"], 1);
    let diags = d["diagnostics"].as_array().unwrap();
    let leak = diags
        .iter()
        .find(|d| d["code"] == "E1005")
        .expect("E1005 published");
    assert_eq!(leak["range"]["start"]["line"], 3);
    assert_eq!(leak["source"], "qf-hdl");
    assert_eq!(leak["severity"], 1);

    let actions = c.request(
        "textDocument/codeAction",
        json!({ "textDocument": { "uri": URI }, "range": leak["range"], "context": { "diagnostics": [] } }),
    );
    let actions = actions.response_result.unwrap();
    let fix = &actions.as_array().unwrap()[0];
    assert_eq!(fix["kind"], "quickfix");
    let edits = fix["edit"]["changes"][URI].as_array().unwrap();
    assert!(
        edits[0]["newText"]
            .as_str()
            .unwrap()
            .contains("discard tmp;"),
        "{fix}"
    );

    // Delete the leaking line incrementally: diagnostics clear.
    c.notify(
        "textDocument/didChange",
        json!({ "textDocument": { "uri": URI, "version": 2 }, "contentChanges": [{ "range": { "start": pos(3, 0), "end": pos(4, 0) }, "text": "" }] }),
    );
    let d = c.diagnostics();
    assert_eq!(d["version"], 2);
    assert_eq!(d["diagnostics"], json!([]), "{d}");

    // Hover and definition on `a` in `cx a, b;` (now line 4).
    let at = json!({ "textDocument": { "uri": URI }, "position": pos(4, 7) });
    let hover = c
        .request("textDocument/hover", at.clone())
        .response_result
        .unwrap();
    assert!(
        hover["contents"]["value"].as_str().unwrap().contains('a'),
        "{hover}"
    );
    let def = c
        .request("textDocument/definition", at)
        .response_result
        .unwrap();
    assert_eq!(def["range"]["start"]["line"], 2, "{def}");

    let symbols = c
        .request(
            "textDocument/documentSymbol",
            json!({ "textDocument": { "uri": URI } }),
        )
        .response_result
        .unwrap();
    assert_eq!(symbols[0]["name"], "Bell");

    let completion = c
        .request(
            "textDocument/completion",
            json!({ "textDocument": { "uri": URI }, "position": pos(5, 0) }),
        )
        .response_result
        .unwrap();
    let labels: Vec<&str> = completion
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["label"].as_str())
        .collect();
    for l in ["measure", "cx", "two_qubit_gates", "Bell"] {
        assert!(labels.contains(&l), "missing {l}");
    }

    let unknown = c.request("textDocument/formatting", json!({ "textDocument": { "uri": URI }, "options": { "tabSize": 4, "insertSpaces": true } }));
    assert_eq!(unknown.response_result.unwrap_err().code, -32601);

    // Closing clears the editor's diagnostics.
    c.notify(
        "textDocument/didClose",
        json!({ "textDocument": { "uri": URI } }),
    );
    assert_eq!(c.diagnostics()["diagnostics"], json!([]));

    assert!(c.request("shutdown", Value::Null).response_result.is_ok());
    c.notify("exit", Value::Null);
    handle.join().unwrap();
}
