//! # qf-lsp — QF-HDL language server
//!
//! Implements the Language Server Protocol over any [`Connection`] (stdio in
//! production, in-memory in tests). Every feature is answered by `qf-api`,
//! so editors, the CLI and the Studio report exactly the same diagnostics.
//!
//! Features: incremental text sync (UTF-16 positions), diagnostics with
//! related locations, hover, go to definition, document symbols, completion,
//! and quick fixes from the diagnostics' suggested edits.

use std::collections::HashMap;
use std::error::Error;

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    PublishDiagnostics,
};
use lsp_types::request::{
    CodeActionRequest, Completion, DocumentSymbolRequest, GotoDefinition, HoverRequest,
    Request as _,
};
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    CodeActionProviderCapability, CompletionItem, CompletionItemKind, CompletionOptions,
    CompletionParams, CompletionResponse, Diagnostic, DiagnosticRelatedInformation,
    DiagnosticSeverity, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse,
    GotoDefinitionParams, GotoDefinitionResponse, Hover, HoverContents, HoverParams,
    HoverProviderCapability, InitializeResult, Location, MarkupContent, MarkupKind, NumberOrString,
    OneOf, Position, PublishDiagnosticsParams, Range, ServerCapabilities, ServerInfo, SymbolKind,
    TextDocumentContentChangeEvent, TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit,
    Uri, WorkspaceEdit,
};
use qf_api::{ApiDiagnostic, Document, Severity};

pub type BoxError = Box<dyn Error + Send + Sync>;

/// Run the server over standard input and output.
pub fn run_stdio() -> Result<(), BoxError> {
    let (conn, io) = Connection::stdio();
    run(&conn)?;
    drop(conn);
    io.join()?;
    Ok(())
}

/// Capabilities announced to the client.
pub fn capabilities() -> ServerCapabilities {
    ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(
            TextDocumentSyncKind::INCREMENTAL,
        )),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        definition_provider: Some(OneOf::Left(true)),
        document_symbol_provider: Some(OneOf::Left(true)),
        completion_provider: Some(CompletionOptions::default()),
        code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
        ..ServerCapabilities::default()
    }
}

/// Run the server on `conn` until the client sends `exit`.
pub fn run(conn: &Connection) -> Result<(), BoxError> {
    let (id, _params) = conn.initialize_start()?;
    let init = InitializeResult {
        capabilities: capabilities(),
        server_info: Some(ServerInfo {
            name: "qf-hdl".into(),
            version: Some(qf_api::VERSION.into()),
        }),
    };
    conn.initialize_finish(id, serde_json::to_value(init)?)?;
    let mut server = Server::default();
    for msg in &conn.receiver {
        match msg {
            Message::Request(req) => {
                if conn.handle_shutdown(&req)? {
                    return Ok(());
                }
                let resp = server.request(req);
                conn.sender.send(Message::Response(resp))?;
            }
            Message::Notification(n) => {
                for out in server.notification(n) {
                    conn.sender.send(Message::Notification(out))?;
                }
            }
            Message::Response(_) => {}
        }
    }
    Ok(())
}

struct Open {
    text: String,
    doc: Document,
}

#[derive(Default)]
struct Server {
    docs: HashMap<Uri, Open>,
}

impl Server {
    fn notification(&mut self, n: Notification) -> Vec<Notification> {
        match n.method.as_str() {
            DidOpenTextDocument::METHOD => {
                let Ok(p) = serde_json::from_value::<DidOpenTextDocumentParams>(n.params) else {
                    return vec![];
                };
                self.set(p.text_document.uri.clone(), p.text_document.text);
                vec![self.publish(&p.text_document.uri, Some(p.text_document.version))]
            }
            DidChangeTextDocument::METHOD => {
                let Ok(p) = serde_json::from_value::<DidChangeTextDocumentParams>(n.params) else {
                    return vec![];
                };
                let uri = p.text_document.uri;
                let Some(open) = self.docs.get(&uri) else {
                    return vec![];
                };
                let mut text = open.text.clone();
                for change in p.content_changes {
                    apply(&mut text, change);
                }
                self.set(uri.clone(), text);
                vec![self.publish(&uri, Some(p.text_document.version))]
            }
            DidCloseTextDocument::METHOD => {
                let Ok(p) = serde_json::from_value::<DidCloseTextDocumentParams>(n.params) else {
                    return vec![];
                };
                self.docs.remove(&p.text_document.uri);
                let params = PublishDiagnosticsParams {
                    uri: p.text_document.uri,
                    diagnostics: vec![],
                    version: None,
                };
                vec![Notification::new(PublishDiagnostics::METHOD.into(), params)]
            }
            _ => vec![],
        }
    }

    fn set(&mut self, uri: Uri, text: String) {
        let name = uri
            .as_str()
            .rsplit('/')
            .next()
            .unwrap_or("input.qf")
            .to_owned();
        let doc = Document::new(name, text.clone());
        self.docs.insert(uri, Open { text, doc });
    }

    fn publish(&self, uri: &Uri, version: Option<i32>) -> Notification {
        let diagnostics = self
            .docs
            .get(uri)
            .map(|o| {
                o.doc
                    .diagnostics()
                    .iter()
                    .map(|d| diagnostic(uri, d))
                    .collect()
            })
            .unwrap_or_default();
        Notification::new(
            PublishDiagnostics::METHOD.into(),
            PublishDiagnosticsParams {
                uri: uri.clone(),
                diagnostics,
                version,
            },
        )
    }

    fn request(&self, req: Request) -> Response {
        let id = req.id.clone();
        let result = match req.method.as_str() {
            HoverRequest::METHOD => self.with::<HoverParams, _>(req, |s, p| s.hover(p)),
            GotoDefinition::METHOD => {
                self.with::<GotoDefinitionParams, _>(req, |s, p| s.definition(p))
            }
            DocumentSymbolRequest::METHOD => {
                self.with::<DocumentSymbolParams, _>(req, |s, p| s.symbols(p))
            }
            Completion::METHOD => self.with::<CompletionParams, _>(req, |s, p| s.completion(p)),
            CodeActionRequest::METHOD => {
                self.with::<CodeActionParams, _>(req, |s, p| s.code_actions(p))
            }
            m => Err((ErrorCode::MethodNotFound, format!("`{m}` is not supported"))),
        };
        match result {
            Ok(v) => Response::new_ok(id, v),
            Err((code, msg)) => Response::new_err(id, code as i32, msg),
        }
    }

    fn with<P, R>(
        &self,
        req: Request,
        f: impl FnOnce(&Self, P) -> Option<R>,
    ) -> Result<serde_json::Value, (ErrorCode, String)>
    where
        P: serde::de::DeserializeOwned,
        R: serde::Serialize,
    {
        let p: P = serde_json::from_value(req.params)
            .map_err(|e| (ErrorCode::InvalidParams, e.to_string()))?;
        Ok(f(self, p).map_or(serde_json::Value::Null, |r| {
            serde_json::to_value(r).unwrap_or_default()
        }))
    }

    fn open(&self, uri: &Uri) -> Option<&Open> {
        self.docs.get(uri)
    }

    fn hover(&self, p: HoverParams) -> Option<Hover> {
        let pp = p.text_document_position_params;
        let o = self.open(&pp.text_document.uri)?;
        let offset = o.doc.offset(api_pos(pp.position));
        let (range, text) = o.doc.hover(offset)?;
        Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: format!("```qfhdl\n{text}\n```"),
            }),
            range: Some(lsp_range(&range)),
        })
    }

    fn definition(&self, p: GotoDefinitionParams) -> Option<GotoDefinitionResponse> {
        let pp = p.text_document_position_params;
        let o = self.open(&pp.text_document.uri)?;
        let target = o.doc.definition(o.doc.offset(api_pos(pp.position)))?;
        Some(GotoDefinitionResponse::Scalar(Location {
            uri: pp.text_document.uri,
            range: lsp_range(&target),
        }))
    }

    fn symbols(&self, p: DocumentSymbolParams) -> Option<DocumentSymbolResponse> {
        let o = self.open(&p.text_document.uri)?;
        let symbols = o
            .doc
            .outline()
            .into_iter()
            .map(|s| {
                #[allow(deprecated)] // `deprecated` is a required field of the struct.
                DocumentSymbol {
                    name: s.name,
                    detail: Some(format!("{:?}", s.kind).to_lowercase()),
                    kind: match s.kind {
                        qf_api::SymbolKind::Module => SymbolKind::MODULE,
                        qf_api::SymbolKind::Unitary => SymbolKind::FUNCTION,
                        qf_api::SymbolKind::Fabric => SymbolKind::STRUCT,
                        qf_api::SymbolKind::Deploy => SymbolKind::EVENT,
                    },
                    tags: None,
                    deprecated: None,
                    range: lsp_range(&s.range),
                    selection_range: lsp_range(&s.selection_range),
                    children: None,
                }
            })
            .collect();
        Some(DocumentSymbolResponse::Nested(symbols))
    }

    fn completion(&self, p: CompletionParams) -> Option<CompletionResponse> {
        let o = self.open(&p.text_document_position.text_document.uri)?;
        let items = o
            .doc
            .completions()
            .into_iter()
            .map(|c| CompletionItem {
                kind: Some(match c.kind {
                    qf_api::CompletionKind::Keyword => CompletionItemKind::KEYWORD,
                    qf_api::CompletionKind::Gate => CompletionItemKind::FUNCTION,
                    qf_api::CompletionKind::Capability => CompletionItemKind::PROPERTY,
                    qf_api::CompletionKind::Metric => CompletionItemKind::FIELD,
                    qf_api::CompletionKind::Callable => CompletionItemKind::MODULE,
                    qf_api::CompletionKind::Fabric => CompletionItemKind::STRUCT,
                }),
                detail: Some(c.detail),
                label: c.label,
                ..CompletionItem::default()
            })
            .collect();
        Some(CompletionResponse::Array(items))
    }

    fn code_actions(&self, p: CodeActionParams) -> Option<Vec<CodeActionOrCommand>> {
        let uri = p.text_document.uri;
        let o = self.open(&uri)?;
        let wanted = p.range;
        let mut actions = Vec::new();
        for d in o.doc.diagnostics() {
            let Some(r) = d.range.as_ref().map(lsp_range) else {
                continue;
            };
            if r.end < wanted.start || wanted.end < r.start {
                continue;
            }
            for s in &d.suggestions {
                let edits = s
                    .edits
                    .iter()
                    .map(|e| TextEdit {
                        range: lsp_range(&e.range),
                        new_text: e.text.clone(),
                    })
                    .collect();
                actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: s.message.clone(),
                    kind: Some(CodeActionKind::QUICKFIX),
                    diagnostics: Some(vec![diagnostic(&uri, d)]),
                    edit: Some(WorkspaceEdit {
                        changes: Some(HashMap::from([(uri.clone(), edits)])),
                        ..WorkspaceEdit::default()
                    }),
                    is_preferred: Some(s.verified),
                    ..CodeAction::default()
                }));
            }
        }
        Some(actions)
    }
}

fn api_pos(p: Position) -> qf_api::Position {
    qf_api::Position {
        line: p.line,
        character: p.character,
    }
}

fn lsp_pos(p: qf_api::Position) -> Position {
    Position {
        line: p.line,
        character: p.character,
    }
}

fn lsp_range(r: &qf_api::Range) -> Range {
    Range {
        start: lsp_pos(r.start),
        end: lsp_pos(r.end),
    }
}

fn diagnostic(uri: &Uri, d: &ApiDiagnostic) -> Diagnostic {
    let range = d.range.as_ref().map(lsp_range).unwrap_or_default();
    let related: Vec<DiagnosticRelatedInformation> = d
        .labels
        .iter()
        .filter(|l| !l.primary)
        .map(|l| DiagnosticRelatedInformation {
            location: Location {
                uri: uri.clone(),
                range: lsp_range(&l.range),
            },
            message: l.message.clone(),
        })
        .collect();
    let mut message = d.message.clone();
    for n in &d.notes {
        message.push_str("\nnote: ");
        message.push_str(n);
    }
    Diagnostic {
        range,
        severity: Some(match d.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
            Severity::Info => DiagnosticSeverity::INFORMATION,
            Severity::Hint => DiagnosticSeverity::HINT,
        }),
        code: Some(NumberOrString::String(d.code.clone())),
        source: Some("qf-hdl".into()),
        message,
        related_information: (!related.is_empty()).then_some(related),
        ..Diagnostic::default()
    }
}

/// Byte offset of a UTF-16 position in `text` (clamped to the line end).
fn offset(text: &str, pos: Position) -> usize {
    let mut line_start = 0;
    for _ in 0..pos.line {
        match text[line_start..].find('\n') {
            Some(i) => line_start += i + 1,
            None => return text.len(),
        }
    }
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |i| line_start + i);
    let mut units = 0;
    for (i, ch) in text[line_start..line_end].char_indices() {
        if units >= pos.character {
            return line_start + i;
        }
        units += ch.len_utf16() as u32;
    }
    line_end
}

fn apply(text: &mut String, change: TextDocumentContentChangeEvent) {
    match change.range {
        Some(r) => {
            let (a, b) = (offset(text, r.start), offset(text, r.end));
            let (a, b) = (a.min(b), a.max(b));
            text.replace_range(a..b, &change.text);
        }
        None => *text = change.text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets() {
        let t = "ab\nπ𝄞x\n";
        assert_eq!(
            offset(
                t,
                Position {
                    line: 1,
                    character: 0
                }
            ),
            3
        );
        assert_eq!(
            offset(
                t,
                Position {
                    line: 1,
                    character: 1
                }
            ),
            5
        );
        // 𝄞 is two UTF-16 units and four bytes.
        assert_eq!(
            offset(
                t,
                Position {
                    line: 1,
                    character: 3
                }
            ),
            9
        );
        assert_eq!(
            offset(
                t,
                Position {
                    line: 1,
                    character: 99
                }
            ),
            10
        );
        assert_eq!(
            offset(
                t,
                Position {
                    line: 9,
                    character: 0
                }
            ),
            t.len()
        );
    }

    #[test]
    fn incremental_edits() {
        let mut t = "h a;\ncx a, b;\n".to_owned();
        let r = Range {
            start: Position {
                line: 1,
                character: 0,
            },
            end: Position {
                line: 1,
                character: 2,
            },
        };
        apply(
            &mut t,
            TextDocumentContentChangeEvent {
                range: Some(r),
                range_length: None,
                text: "cz".into(),
            },
        );
        assert_eq!(t, "h a;\ncz a, b;\n");
    }
}
