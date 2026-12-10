//! Recursive-descent parser for the core grammar of manuscript §11.
//!
//! Errors are recovered at statement and declaration boundaries, so a single
//! parse reports every independent syntax error.

use crate::ast::*;
use crate::diag::{Diagnostic, Suggestion, TextEdit};
use crate::lexer::{Kw, Punct, TIME_UNITS, TokKind, Token, describe, lex};
use crate::span::Span;

/// Result of parsing: a (possibly partial) AST and all diagnostics.
#[derive(Debug, Clone)]
pub struct ParseOutput {
    pub file: File,
    pub diagnostics: Vec<Diagnostic>,
}

impl ParseOutput {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Parse a complete source file.
pub fn parse(src: &str) -> ParseOutput {
    let (toks, mut diagnostics) = lex(src);
    let mut p = Parser {
        src,
        toks,
        pos: 0,
        diags: Vec::new(),
    };
    let file = p.file();
    diagnostics.append(&mut p.diags);
    crate::diag::sort(&mut diagnostics);
    ParseOutput { file, diagnostics }
}

/// Marker: a diagnostic has been emitted and the caller must resynchronize.
#[derive(Debug)]
struct Recover;

type PResult<T> = Result<T, Recover>;

struct Parser<'s> {
    src: &'s str,
    toks: Vec<Token>,
    pos: usize,
    diags: Vec<Diagnostic>,
}

const GRAMMAR_RULE: &str = "§11 grammar";

impl<'s> Parser<'s> {
    // ── token helpers ───────────────────────────────────────────────────────

    fn peek(&self) -> Token {
        self.toks[self.pos]
    }

    fn peek_at(&self, k: usize) -> Token {
        self.toks[(self.pos + k).min(self.toks.len() - 1)]
    }

    fn bump(&mut self) -> Token {
        let t = self.toks[self.pos];
        if t.kind != TokKind::Eof {
            self.pos += 1;
        }
        t
    }

    fn prev_span(&self) -> Span {
        if self.pos == 0 {
            Span::new(0, 0)
        } else {
            self.toks[self.pos - 1].span
        }
    }

    fn text(&self, t: Token) -> &'s str {
        t.text(self.src)
    }

    fn at_punct(&self, p: Punct) -> bool {
        self.peek().kind == TokKind::Punct(p)
    }

    fn at_kw(&self, k: Kw) -> bool {
        self.peek().kind == TokKind::Kw(k)
    }

    fn eat_punct(&mut self, p: Punct) -> bool {
        if self.at_punct(p) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, k: Kw) -> bool {
        if self.at_kw(k) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn unexpected(&mut self, expected: &str) -> Recover {
        let t = self.peek();
        let found = describe(t.kind, self.text(t));
        let mut d = Diagnostic::error("E0001", format!("expected {expected}, found {found}"))
            .with_primary(t.span, format!("expected {expected}"))
            .with_rule(GRAMMAR_RULE);
        if let TokKind::Kw(k) = t.kind {
            if expected.contains("identifier") {
                d = d.with_note(format!(
                    "`{}` is a reserved word and cannot be used as an identifier",
                    k.as_str()
                ));
            }
        }
        self.diags.push(d);
        Recover
    }

    fn expect_punct(&mut self, p: Punct) -> PResult<Span> {
        if self.at_punct(p) {
            return Ok(self.bump().span);
        }
        if p == Punct::Semi {
            // Point just after the previous token: the most useful location.
            let after = self.prev_span().end as usize;
            let t = self.peek();
            let found = describe(t.kind, self.text(t));
            self.diags.push(
                Diagnostic::error("E0001", format!("expected `;`, found {found}"))
                    .with_primary(Span::new(after, after), "missing `;`")
                    .with_secondary(t.span, "unexpected here")
                    .with_rule(GRAMMAR_RULE)
                    .with_suggestion(Suggestion {
                        message: "insert `;`".into(),
                        edits: vec![TextEdit {
                            span: Span::new(after, after),
                            text: ";".into(),
                        }],
                        verified: false,
                    }),
            );
            return Err(Recover);
        }
        Err(self.unexpected(&format!("`{}`", p.as_str())))
    }

    fn expect_kw(&mut self, k: Kw) -> PResult<Span> {
        if self.at_kw(k) {
            return Ok(self.bump().span);
        }
        Err(self.unexpected(&format!("`{}`", k.as_str())))
    }

    fn ident(&mut self) -> PResult<Ident> {
        let t = self.peek();
        if t.kind == TokKind::Ident {
            self.bump();
            return Ok(Ident {
                name: self.text(t).to_owned(),
                span: t.span,
            });
        }
        Err(self.unexpected("an identifier"))
    }

    /// `name` of the grammar: identifiers or reserved words.
    fn name(&mut self) -> PResult<Ident> {
        let t = self.peek();
        if matches!(t.kind, TokKind::Ident | TokKind::Kw(_)) {
            self.bump();
            return Ok(Ident {
                name: self.text(t).to_owned(),
                span: t.span,
            });
        }
        Err(self.unexpected("a name"))
    }

    fn integer(&mut self) -> PResult<IntLit> {
        let t = self.peek();
        if t.kind == TokKind::Int {
            self.bump();
            return match self.text(t).parse::<u64>() {
                Ok(value) => Ok(IntLit {
                    value,
                    span: t.span,
                }),
                Err(_) => {
                    self.diags.push(
                        Diagnostic::error("E0003", "integer literal is too large")
                            .with_primary(t.span, "exceeds 64 bits"),
                    );
                    Err(Recover)
                }
            };
        }
        Err(self.unexpected("an integer"))
    }

    fn time_lit(&mut self) -> PResult<(TimeLit, Span)> {
        let t = self.peek();
        match t.kind {
            TokKind::Time => {
                self.bump();
                let text = self.text(t);
                let split = text
                    .find(|c: char| c.is_ascii_alphabetic())
                    .unwrap_or(text.len());
                let unit = TimeUnit::from_suffix(&text[split..]).ok_or(Recover)?;
                Ok((
                    TimeLit {
                        number: text[..split].to_owned(),
                        unit,
                    },
                    t.span,
                ))
            }
            // `2 us` (separated by whitespace) is accepted, as by the reference recognizer.
            TokKind::Int | TokKind::Decimal if self.is_unit(self.peek_at(1)) => {
                self.bump();
                let u = self.bump();
                let unit = TimeUnit::from_suffix(self.text(u)).ok_or(Recover)?;
                Ok((
                    TimeLit {
                        number: self.text(t).to_owned(),
                        unit,
                    },
                    t.span.to(u.span),
                ))
            }
            _ => Err(self.unexpected("a time literal such as `100ns`")),
        }
    }

    fn is_unit(&self, t: Token) -> bool {
        matches!(t.kind, TokKind::Ident | TokKind::Kw(Kw::S)) && TIME_UNITS.contains(&self.text(t))
    }

    // ── recovery ────────────────────────────────────────────────────────────

    /// Skip to just after the next `;` at the current nesting depth, or stop
    /// before a closing `}` that ends the enclosing block.
    fn sync_stmt(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek().kind {
                TokKind::Eof => return,
                TokKind::Punct(Punct::Semi) if depth == 0 => {
                    self.bump();
                    return;
                }
                TokKind::Punct(Punct::LBrace) => depth += 1,
                TokKind::Punct(Punct::RBrace) => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                    if depth == 0 {
                        self.bump();
                        return;
                    }
                }
                _ => {}
            }
            self.bump();
        }
    }

    /// Skip to the next top-level declaration keyword.
    fn sync_decl(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek().kind {
                TokKind::Eof => return,
                TokKind::Kw(Kw::Module | Kw::Unitary | Kw::Fabric | Kw::Deploy) if depth == 0 => {
                    return;
                }
                TokKind::Punct(Punct::LBrace) => depth += 1,
                TokKind::Punct(Punct::RBrace) => depth = (depth - 1).max(0),
                _ => {}
            }
            self.bump();
        }
    }

    // ── file and declarations ───────────────────────────────────────────────

    fn file(&mut self) -> File {
        let version = self.version();
        let mut decls = Vec::new();
        while self.peek().kind != TokKind::Eof {
            let before = self.pos;
            match self.decl() {
                Ok(d) => decls.push(d),
                Err(Recover) => {
                    if self.pos == before {
                        self.bump();
                    }
                    self.sync_decl();
                }
            }
        }
        File { version, decls }
    }

    fn version(&mut self) -> Option<Version> {
        if !self.at_kw(Kw::Qfhdl) {
            let t = self.peek();
            self.diags.push(
                Diagnostic::error("E0005", "missing version declaration")
                    .with_primary(
                        Span::new(t.span.start as usize, t.span.start as usize),
                        "expected `qfhdl 0.1;` here",
                    )
                    .with_note("complete files must begin with a single version declaration")
                    .with_rule("§11 file = version, { decl }")
                    .with_suggestion(Suggestion {
                        message: "insert `qfhdl 0.1;`".into(),
                        edits: vec![TextEdit {
                            span: Span::new(t.span.start as usize, t.span.start as usize),
                            text: "qfhdl 0.1;\n".into(),
                        }],
                        verified: false,
                    }),
            );
            return None;
        }
        let start = self.bump().span;
        let t = self.peek();
        if t.kind != TokKind::Decimal {
            let _ = self.unexpected("a decimal version such as `0.1`");
            self.sync_stmt();
            return None;
        }
        self.bump();
        let text = self.text(t).to_owned();
        if self.expect_punct(Punct::Semi).is_err() {
            self.sync_stmt();
        }
        Some(Version {
            text,
            span: start.to(t.span),
        })
    }

    fn decl(&mut self) -> PResult<Decl> {
        match self.peek().kind {
            TokKind::Kw(Kw::Module) => self.module().map(Decl::Module),
            TokKind::Kw(Kw::Unitary) => self.unitary().map(Decl::Unitary),
            TokKind::Kw(Kw::Fabric) => self.fabric().map(Decl::Fabric),
            TokKind::Kw(Kw::Deploy) => self.deploy().map(Decl::Deploy),
            TokKind::Kw(Kw::Qfhdl) => {
                let t = self.peek();
                self.diags.push(
                    Diagnostic::error("E0005", "duplicate or misplaced version declaration")
                        .with_primary(
                            t.span,
                            "only one version declaration, at the start of the file",
                        )
                        .with_rule("§11 file = version, { decl }"),
                );
                self.bump();
                Err(Recover)
            }
            _ => Err(self.unexpected("`module`, `unitary`, `fabric` or `deploy`")),
        }
    }

    fn module(&mut self) -> PResult<ModuleDecl> {
        let start = self.expect_kw(Kw::Module)?;
        let name = self.ident()?;
        let mut generics = Vec::new();
        if self.eat_punct(Punct::Lt) {
            loop {
                self.expect_kw(Kw::Const)?;
                let g = self.ident()?;
                self.expect_punct(Punct::Colon)?;
                self.expect_kw(Kw::Uint)?;
                generics.push(g);
                if !self.eat_punct(Punct::Comma) {
                    break;
                }
            }
            self.expect_punct(Punct::Gt)?;
        }
        let params = self.params()?;
        let ret = if self.eat_punct(Punct::Arrow) {
            Some(self.ty()?)
        } else {
            None
        };
        let body = self.block()?;
        Ok(ModuleDecl {
            span: start.to(body.span),
            name,
            generics,
            params,
            ret,
            body,
        })
    }

    fn unitary(&mut self) -> PResult<UnitaryDecl> {
        let start = self.expect_kw(Kw::Unitary)?;
        let name = self.ident()?;
        let params = self.params()?;
        let body = self.block()?;
        Ok(UnitaryDecl {
            span: start.to(body.span),
            name,
            params,
            body,
        })
    }

    fn params(&mut self) -> PResult<Vec<Param>> {
        self.expect_punct(Punct::LParen)?;
        let mut params = Vec::new();
        if !self.at_punct(Punct::RParen) {
            loop {
                let start = self.peek().span;
                let mode = if self.eat_kw(Kw::In) {
                    ParamMode::In
                } else if self.eat_kw(Kw::Inout) {
                    ParamMode::Inout
                } else {
                    ParamMode::Default
                };
                let ty = self.ty()?;
                let name = self.ident()?;
                params.push(Param {
                    span: start.to(name.span),
                    mode,
                    ty,
                    name,
                });
                if !self.eat_punct(Punct::Comma) {
                    break;
                }
            }
        }
        self.expect_punct(Punct::RParen)?;
        Ok(params)
    }

    fn ty(&mut self) -> PResult<Type> {
        let t = self.peek();
        let base = match t.kind {
            TokKind::Kw(Kw::Qubit) => BaseType::Qubit,
            TokKind::Kw(Kw::Bit) => BaseType::Bit,
            TokKind::Kw(Kw::Uint) => BaseType::Uint,
            TokKind::Kw(Kw::Bool) => BaseType::Bool,
            _ => return Err(self.unexpected("a type (`qubit`, `bit`, `uint` or `bool`)")),
        };
        self.bump();
        let mut span = t.span;
        let size = if self.eat_punct(Punct::LBracket) {
            let e = self.expr()?;
            span = span.to(self.expect_punct(Punct::RBracket)?);
            Some(e)
        } else {
            None
        };
        Ok(Type { base, size, span })
    }

    // ── blocks and statements ───────────────────────────────────────────────

    fn block(&mut self) -> PResult<Block> {
        let open = self.expect_punct(Punct::LBrace)?;
        let mut stmts = Vec::new();
        loop {
            match self.peek().kind {
                TokKind::Punct(Punct::RBrace) => break,
                TokKind::Eof => {
                    self.diags.push(
                        Diagnostic::error("E0001", "unclosed block")
                            .with_primary(open, "this `{` is never closed")
                            .with_rule(GRAMMAR_RULE),
                    );
                    return Err(Recover);
                }
                _ => {
                    let before = self.pos;
                    match self.stmt() {
                        Ok(s) => stmts.push(s),
                        Err(Recover) => {
                            if self.pos == before {
                                self.bump();
                            }
                            self.sync_stmt();
                        }
                    }
                }
            }
        }
        let close = self.bump().span;
        Ok(Block {
            stmts,
            span: open.to(close),
        })
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        let start = self.peek().span;
        let kind = match self.peek().kind {
            TokKind::Kw(Kw::Qubit) => {
                self.bump();
                let mut vars = vec![self.var_decl()?];
                while self.eat_punct(Punct::Comma) {
                    vars.push(self.var_decl()?);
                }
                self.expect_punct(Punct::Semi)?;
                StmtKind::Qubit { vars }
            }
            TokKind::Kw(Kw::Let) => {
                self.bump();
                let name = self.ident()?;
                self.expect_punct(Punct::Assign)?;
                let value = if self.eat_kw(Kw::Measure) {
                    LetValue::Measure(self.operand()?)
                } else if self.call_ahead() {
                    LetValue::Call(self.call_expr(false)?)
                } else {
                    LetValue::Expr(self.expr()?)
                };
                self.expect_punct(Punct::Semi)?;
                StmtKind::Let { name, value }
            }
            TokKind::Kw(k) if k.is_gate() => {
                let t = self.bump();
                let gate = Ident {
                    name: self.text(t).to_owned(),
                    span: t.span,
                };
                let mut params = Vec::new();
                if self.eat_punct(Punct::LParen) {
                    params.push(self.expr()?);
                    while self.eat_punct(Punct::Comma) {
                        params.push(self.expr()?);
                    }
                    self.expect_punct(Punct::RParen)?;
                }
                let operands = self.operands()?;
                self.expect_punct(Punct::Semi)?;
                StmtKind::Gate {
                    gate,
                    params,
                    operands,
                }
            }
            TokKind::Kw(Kw::Adjoint) | TokKind::Ident => {
                let adjoint = self.eat_kw(Kw::Adjoint);
                let call = self.call_expr(adjoint)?;
                self.expect_punct(Punct::Semi)?;
                StmtKind::Call(call)
            }
            TokKind::Kw(Kw::If) => {
                self.bump();
                let cond = self.expr()?;
                let then_block = self.block()?;
                let else_block = if self.eat_kw(Kw::Else) {
                    if self.at_kw(Kw::If) {
                        let t = self.peek();
                        self.diags.push(
                            Diagnostic::error("E0001", "`else if` is not part of the core grammar")
                                .with_primary(t.span, "expected `{` after `else`")
                                .with_note("write `else { if … { … } }`")
                                .with_rule("§11 cond = \"if\", expr, block, [\"else\", block]"),
                        );
                        return Err(Recover);
                    }
                    Some(self.block()?)
                } else {
                    None
                };
                StmtKind::If {
                    cond,
                    then_block,
                    else_block,
                }
            }
            TokKind::Kw(Kw::For) => {
                self.bump();
                let var = self.ident()?;
                self.expect_kw(Kw::In)?;
                let start_e = self.expr()?;
                self.expect_punct(Punct::DotDot)?;
                let end_e = self.expr()?;
                let body = self.block()?;
                StmtKind::For {
                    var,
                    start: start_e,
                    end: end_e,
                    body,
                }
            }
            TokKind::Kw(Kw::Parallel) => {
                self.bump();
                StmtKind::Parallel {
                    body: self.block()?,
                }
            }
            TokKind::Kw(Kw::Return) => {
                self.bump();
                if self.at_kw(Kw::Measure) {
                    let t = self.peek();
                    self.diags.push(
                        Diagnostic::error("E0001", "`return measure` is not part of the core language")
                            .with_primary(t.span, "expected an operand")
                            .with_note("measure into a `let` binding, discard the qubits, then return the binding")
                            .with_rule("§11 (revision 3): no `return measure` in the core"),
                    );
                    return Err(Recover);
                }
                let value = self.operand()?;
                self.expect_punct(Punct::Semi)?;
                StmtKind::Return { value }
            }
            TokKind::Kw(Kw::Discard) => {
                self.bump();
                let target = self.operand()?;
                self.expect_punct(Punct::Semi)?;
                StmtKind::Discard { target }
            }
            TokKind::Kw(Kw::Measure) => {
                let t = self.peek();
                self.diags.push(
                    Diagnostic::error("E0001", "a measurement result must be bound with `let`")
                        .with_primary(t.span, "`measure` cannot start a statement")
                        .with_note("write `let m = measure q;`")
                        .with_rule("§11 let = \"let\", id, \"=\", (\"measure\", operand | expr)"),
                );
                return Err(Recover);
            }
            _ => return Err(self.unexpected("a statement")),
        };
        Ok(Stmt {
            kind,
            span: start.to(self.prev_span()),
        })
    }

    /// Whether the tokens ahead form the head of a `call_expr`: an identifier
    /// followed by `(`, or by `generic_args` and `(`.
    ///
    /// Used after `let x =`, where a call and an expression may both start with
    /// an identifier. The test mirrors the ordered choice of the grammar
    /// (`call_expr | expr`): whenever it holds, no expression followed by `;`
    /// can match, because expressions contain no `(` after a name and
    /// comparisons do not chain, so committing to the call never rejects a
    /// program the grammar accepts.
    fn call_ahead(&self) -> bool {
        if self.peek().kind != TokKind::Ident {
            return false;
        }
        let at = |k: usize, p: Punct| self.peek_at(k).kind == TokKind::Punct(p);
        if at(1, Punct::LParen) {
            return true;
        }
        if !at(1, Punct::Lt) {
            return false;
        }
        let mut k = 2;
        loop {
            if !matches!(self.peek_at(k).kind, TokKind::Int | TokKind::Ident) {
                return false;
            }
            k += 1;
            if at(k, Punct::Comma) {
                k += 1;
            } else {
                return at(k, Punct::Gt) && at(k + 1, Punct::LParen);
            }
        }
    }

    /// `call_expr = id , [ generic_args ] , "(" , [ operands ] , ")"`.
    /// The caller has already consumed `adjoint`, if present.
    fn call_expr(&mut self, adjoint: bool) -> PResult<CallExpr> {
        let callee = self.ident()?;
        let generic_args = if self.at_punct(Punct::Lt) {
            self.generic_args()?
        } else {
            Vec::new()
        };
        self.expect_punct(Punct::LParen)?;
        let args = if self.at_punct(Punct::RParen) {
            Vec::new()
        } else {
            self.operands()?
        };
        let close = self.expect_punct(Punct::RParen)?;
        Ok(CallExpr {
            adjoint,
            span: callee.span.to(close),
            callee,
            generic_args,
            args,
        })
    }

    /// `generic_args = "<" , generic_arg , { "," , generic_arg } , ">"`.
    fn generic_args(&mut self) -> PResult<Vec<GenericArg>> {
        self.expect_punct(Punct::Lt)?;
        let mut args = Vec::new();
        loop {
            match self.peek().kind {
                TokKind::Int => args.push(GenericArg::Int(self.integer()?)),
                TokKind::Ident => args.push(GenericArg::Name(self.ident()?)),
                _ => return Err(self.unexpected("an integer or identifier")),
            }
            if !self.eat_punct(Punct::Comma) {
                break;
            }
        }
        self.expect_punct(Punct::Gt)?;
        Ok(args)
    }

    fn var_decl(&mut self) -> PResult<VarDecl> {
        let name = self.ident()?;
        let mut span = name.span;
        let size = if self.eat_punct(Punct::LBracket) {
            let e = self.expr()?;
            span = span.to(self.expect_punct(Punct::RBracket)?);
            Some(e)
        } else {
            None
        };
        let port = if self.eat_punct(Punct::At) {
            self.expect_kw(Kw::Port)?;
            self.expect_punct(Punct::LParen)?;
            let label = self.ident()?;
            span = span.to(self.expect_punct(Punct::RParen)?);
            Some(label)
        } else {
            None
        };
        Ok(VarDecl {
            name,
            size,
            port,
            span,
        })
    }

    fn operands(&mut self) -> PResult<Vec<Operand>> {
        let mut v = vec![self.operand()?];
        while self.eat_punct(Punct::Comma) {
            v.push(self.operand()?);
        }
        Ok(v)
    }

    fn operand(&mut self) -> PResult<Operand> {
        if self.at_punct(Punct::LBracket) {
            let open = self.bump().span;
            let items = self.operands()?;
            let close = self.expect_punct(Punct::RBracket)?;
            return Ok(Operand::List {
                items,
                span: open.to(close),
            });
        }
        let name = self.ident()?;
        let mut span = name.span;
        let index = if self.eat_punct(Punct::LBracket) {
            let e = self.expr()?;
            span = span.to(self.expect_punct(Punct::RBracket)?);
            Some(Box::new(e))
        } else {
            None
        };
        Ok(Operand::Name { name, index, span })
    }

    // ── fabric and deploy ───────────────────────────────────────────────────

    fn fabric(&mut self) -> PResult<FabricDecl> {
        let start = self.expect_kw(Kw::Fabric)?;
        let name = self.ident()?;
        self.expect_punct(Punct::LBrace)?;
        let mut items = Vec::new();
        while !self.at_punct(Punct::RBrace) {
            if self.peek().kind == TokKind::Eof {
                return Err(self.unexpected("`}`"));
            }
            let before = self.pos;
            match self.fabric_item() {
                Ok(i) => items.push(i),
                Err(Recover) => {
                    if self.pos == before {
                        self.bump();
                    }
                    self.sync_stmt();
                }
            }
        }
        let end = self.bump().span;
        Ok(FabricDecl {
            name,
            items,
            span: start.to(end),
        })
    }

    fn fabric_item(&mut self) -> PResult<FabricItem> {
        let start = self.peek().span;
        let item = match self.peek().kind {
            TokKind::Kw(Kw::Sites) => {
                self.bump();
                let count = self.integer()?;
                let end = self.expect_punct(Punct::Semi)?;
                FabricItem::Sites {
                    count,
                    span: start.to(end),
                }
            }
            TokKind::Kw(Kw::Connect) => {
                self.bump();
                let a = self.integer()?;
                self.expect_punct(Punct::BiArrow)?;
                let b = self.integer()?;
                let end = self.expect_punct(Punct::Semi)?;
                FabricItem::Connect {
                    a,
                    b,
                    span: start.to(end),
                }
            }
            TokKind::Kw(Kw::Native) => {
                self.bump();
                self.expect_punct(Punct::LBrace)?;
                let mut names = vec![self.name()?];
                while self.eat_punct(Punct::Comma) {
                    names.push(self.name()?);
                }
                self.expect_punct(Punct::RBrace)?;
                let end = self.expect_punct(Punct::Semi)?;
                FabricItem::Native {
                    names,
                    span: start.to(end),
                }
            }
            TokKind::Kw(Kw::Switchable) => {
                self.bump();
                let a = self.integer()?;
                self.expect_punct(Punct::BiArrow)?;
                let b = self.integer()?;
                self.expect_kw(Kw::Initially)?;
                let initially_on = if self.eat_kw(Kw::On) {
                    true
                } else if self.eat_kw(Kw::Off) {
                    false
                } else {
                    return Err(self.unexpected("`on` or `off`"));
                };
                let end = self.expect_punct(Punct::Semi)?;
                FabricItem::Switchable {
                    a,
                    b,
                    initially_on,
                    span: start.to(end),
                }
            }
            TokKind::Kw(Kw::Duration) => {
                self.bump();
                let name = self.name()?;
                self.expect_punct(Punct::Assign)?;
                let (value, value_span) = self.time_lit()?;
                let end = self.expect_punct(Punct::Semi)?;
                FabricItem::Duration {
                    name,
                    value,
                    value_span,
                    span: start.to(end),
                }
            }
            TokKind::Kw(Kw::Error) => {
                self.bump();
                let name = self.name()?;
                self.expect_punct(Punct::Assign)?;
                let t = self.peek();
                if !matches!(t.kind, TokKind::Int | TokKind::Decimal) {
                    return Err(self.unexpected("a probability such as `0.001`"));
                }
                self.bump();
                let end = self.expect_punct(Punct::Semi)?;
                FabricItem::Error {
                    name,
                    value: self.text(t).to_owned(),
                    value_span: t.span,
                    span: start.to(end),
                }
            }
            _ => {
                return Err(self.unexpected(
                    "a fabric item (`sites`, `connect`, `native`, `switchable`, `duration` or `error`)",
                ));
            }
        };
        Ok(item)
    }

    fn deploy(&mut self) -> PResult<DeployDecl> {
        let start = self.expect_kw(Kw::Deploy)?;
        let module = self.ident()?;
        let generic_args = if self.at_punct(Punct::Lt) {
            self.generic_args()?
        } else {
            Vec::new()
        };
        self.expect_kw(Kw::On)?;
        let fabric = self.ident()?;
        self.expect_punct(Punct::LBrace)?;
        let mut rules = Vec::new();
        while !self.at_punct(Punct::RBrace) {
            if self.peek().kind == TokKind::Eof {
                return Err(self.unexpected("`}`"));
            }
            let before = self.pos;
            match self.rule() {
                Ok(r) => rules.push(r),
                Err(Recover) => {
                    if self.pos == before {
                        self.bump();
                    }
                    self.sync_stmt();
                }
            }
        }
        let end = self.bump().span;
        Ok(DeployDecl {
            module,
            generic_args,
            fabric,
            rules,
            span: start.to(end),
        })
    }

    fn rule(&mut self) -> PResult<Rule> {
        let start = self.peek().span;
        match self.peek().kind {
            TokKind::Kw(Kw::Place) => {
                self.bump();
                let label = self.ident()?;
                let index = if self.eat_punct(Punct::LBracket) {
                    let e = self.expr()?;
                    self.expect_punct(Punct::RBracket)?;
                    Some(e)
                } else {
                    None
                };
                self.expect_kw(Kw::At)?;
                let site = self.integer()?;
                let end = self.expect_punct(Punct::Semi)?;
                Ok(Rule::Place {
                    label,
                    index,
                    site,
                    span: start.to(end),
                })
            }
            TokKind::Kw(Kw::Require) => {
                self.bump();
                let expr = self.expr()?;
                let end = self.expect_punct(Punct::Semi)?;
                Ok(Rule::Require {
                    expr,
                    span: start.to(end),
                })
            }
            TokKind::Kw(Kw::Prefer) => {
                self.bump();
                self.expect_kw(Kw::Minimize)?;
                let metric = self.ident()?;
                let end = self.expect_punct(Punct::Semi)?;
                Ok(Rule::Prefer {
                    metric,
                    span: start.to(end),
                })
            }
            _ => Err(self.unexpected("`place`, `require` or `prefer`")),
        }
    }

    // ── expressions ─────────────────────────────────────────────────────────

    fn expr(&mut self) -> PResult<Expr> {
        self.disjunction()
    }

    fn binary_left(
        &mut self,
        ops: &[(Punct, BinaryOp)],
        next: fn(&mut Self) -> PResult<Expr>,
    ) -> PResult<Expr> {
        let mut lhs = next(self)?;
        'outer: loop {
            for (p, op) in ops {
                if self.eat_punct(*p) {
                    let rhs = next(self)?;
                    lhs = Expr {
                        span: lhs.span.to(rhs.span),
                        kind: ExprKind::Binary {
                            op: *op,
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                        },
                    };
                    continue 'outer;
                }
            }
            return Ok(lhs);
        }
    }

    fn disjunction(&mut self) -> PResult<Expr> {
        self.binary_left(&[(Punct::OrOr, BinaryOp::Or)], Self::conjunction)
    }

    fn conjunction(&mut self) -> PResult<Expr> {
        self.binary_left(&[(Punct::AndAnd, BinaryOp::And)], Self::comparison)
    }

    fn comparison(&mut self) -> PResult<Expr> {
        const OPS: [(Punct, BinaryOp); 6] = [
            (Punct::EqEq, BinaryOp::Eq),
            (Punct::NotEq, BinaryOp::Ne),
            (Punct::Le, BinaryOp::Le),
            (Punct::Ge, BinaryOp::Ge),
            (Punct::Lt, BinaryOp::Lt),
            (Punct::Gt, BinaryOp::Gt),
        ];
        let lhs = self.additive()?;
        for (p, op) in OPS {
            if self.eat_punct(p) {
                let rhs = self.additive()?;
                if let Some((p2, _)) = OPS.iter().find(|(q, _)| self.at_punct(*q)) {
                    let t = self.peek();
                    self.diags.push(
                        Diagnostic::error("E0001", "comparison operators do not chain")
                            .with_primary(t.span, format!("second `{}` here", p2.as_str()))
                            .with_note("use `&&` to combine comparisons, e.g. `a < b && b < c`")
                            .with_rule("§11 comparison operators do not chain"),
                    );
                    return Err(Recover);
                }
                return Ok(Expr {
                    span: lhs.span.to(rhs.span),
                    kind: ExprKind::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                });
            }
        }
        Ok(lhs)
    }

    fn additive(&mut self) -> PResult<Expr> {
        self.binary_left(
            &[(Punct::Plus, BinaryOp::Add), (Punct::Minus, BinaryOp::Sub)],
            Self::product,
        )
    }

    fn product(&mut self) -> PResult<Expr> {
        self.binary_left(
            &[(Punct::Star, BinaryOp::Mul), (Punct::Slash, BinaryOp::Div)],
            Self::unary,
        )
    }

    fn unary(&mut self) -> PResult<Expr> {
        let t = self.peek();
        let op = match t.kind {
            TokKind::Punct(Punct::Minus) => UnaryOp::Neg,
            TokKind::Punct(Punct::Bang) => UnaryOp::Not,
            _ => return self.primary(),
        };
        self.bump();
        let operand = self.unary()?;
        Ok(Expr {
            span: t.span.to(operand.span),
            kind: ExprKind::Unary {
                op,
                operand: Box::new(operand),
            },
        })
    }

    fn primary(&mut self) -> PResult<Expr> {
        let t = self.peek();
        let kind = match t.kind {
            TokKind::Time => {
                let (lit, span) = self.time_lit()?;
                return Ok(Expr {
                    kind: ExprKind::Time(lit),
                    span,
                });
            }
            TokKind::Int | TokKind::Decimal if self.is_unit(self.peek_at(1)) => {
                let (lit, span) = self.time_lit()?;
                return Ok(Expr {
                    kind: ExprKind::Time(lit),
                    span,
                });
            }
            TokKind::Int => {
                self.bump();
                ExprKind::Int {
                    text: self.text(t).to_owned(),
                }
            }
            TokKind::Decimal => {
                self.bump();
                ExprKind::Decimal {
                    text: self.text(t).to_owned(),
                }
            }
            TokKind::Kw(Kw::Pi) => {
                self.bump();
                ExprKind::Pi
            }
            TokKind::Kw(Kw::True) | TokKind::Kw(Kw::False) => {
                self.bump();
                ExprKind::Bool {
                    value: t.kind == TokKind::Kw(Kw::True),
                }
            }
            TokKind::Ident => {
                let name = self.ident()?;
                let mut span = name.span;
                let index = if self.eat_punct(Punct::LBracket) {
                    let e = self.expr()?;
                    span = span.to(self.expect_punct(Punct::RBracket)?);
                    Some(Box::new(e))
                } else {
                    None
                };
                return Ok(Expr {
                    kind: ExprKind::Name { name, index },
                    span,
                });
            }
            TokKind::Punct(Punct::LParen) => {
                self.bump();
                let inner = self.expr()?;
                let close = self.expect_punct(Punct::RParen)?;
                return Ok(Expr {
                    kind: ExprKind::Paren {
                        inner: Box::new(inner),
                    },
                    span: t.span.to(close),
                });
            }
            _ => return Err(self.unexpected("an expression")),
        };
        Ok(Expr { kind, span: t.span })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(src: &str) -> File {
        let out = parse(src);
        assert!(!out.has_errors(), "{src}\n{:#?}", out.diagnostics);
        out.file
    }

    fn errs(src: &str) -> Vec<Diagnostic> {
        let out = parse(src);
        assert!(out.has_errors(), "accepted invalid source: {src}");
        out.diagnostics
    }

    #[test]
    fn bell_module_parses() {
        let f = ok(
            "qfhdl 0.1;\nmodule Bell() -> bit[2] {\n qubit a @port(ctrl), b @port(target);\n h a;\n cx a, b;\n let result = measure [a, b];\n discard a;\n discard b;\n return result;\n}",
        );
        let Decl::Module(m) = &f.decls[0] else {
            panic!()
        };
        assert_eq!(m.body.stmts.len(), 7);
        assert_eq!(f.version.unwrap().text, "0.1");
    }

    #[test]
    fn error_recovery_reports_multiple_errors() {
        let d = errs(
            "qfhdl 0.1;\nmodule M() {\n h q\n x q;\n cx q q;\n}\nmodule N() { qubit measure; }",
        );
        assert!(d.len() >= 3, "{d:#?}");
        assert!(d[0].suggestions[0].edits[0].text == ";");
    }

    #[test]
    fn helpful_messages() {
        let d = errs("qfhdl 0.1; module M(){qubit q; return measure q;}");
        assert!(d[0].message.contains("return measure"));
        let d = errs("qfhdl 0.1; module M(){if 1 < 2 < 3 {}}");
        assert!(d[0].message.contains("do not chain"));
        let d = errs("module M(){}");
        assert_eq!(d[0].code, "E0005");
    }

    #[test]
    fn time_literals_in_expressions() {
        let f = ok("qfhdl 0.1; deploy M on F { require latency <= 2us; require latency <= 3 us; }");
        let Decl::Deploy(d) = &f.decls[0] else {
            panic!()
        };
        assert_eq!(d.rules.len(), 2);
    }

    fn first_stmt(f: &File) -> &StmtKind {
        let Decl::Module(m) = &f.decls[0] else {
            panic!("expected a module")
        };
        &m.body.stmts[0].kind
    }

    #[test]
    fn let_binds_call_results() {
        let f = ok("qfhdl 0.1; module M(){let b = Teleport(a);}");
        let StmtKind::Let {
            value: LetValue::Call(c),
            ..
        } = first_stmt(&f)
        else {
            panic!("expected a call binding")
        };
        assert_eq!(c.callee.name, "Teleport");
        assert!(c.generic_args.is_empty() && !c.adjoint);
        assert_eq!(c.args.len(), 1);

        let f = ok("qfhdl 0.1; module M(){let r = Ghz<3, K>();}");
        let StmtKind::Let {
            value: LetValue::Call(c),
            ..
        } = first_stmt(&f)
        else {
            panic!("expected a call binding")
        };
        assert_eq!(c.generic_args.len(), 2);
        assert!(c.args.is_empty());
    }

    #[test]
    fn comparisons_after_let_stay_expressions() {
        for src in [
            "qfhdl 0.1; module M(){let c = n < 3;}",
            "qfhdl 0.1; module M(){let c = n < k;}",
            "qfhdl 0.1; module M(){let c = (n) < (3);}",
        ] {
            let f = ok(src);
            assert!(
                matches!(
                    first_stmt(&f),
                    StmtKind::Let {
                        value: LetValue::Expr(_),
                        ..
                    }
                ),
                "{src}"
            );
        }
        // Neither a call nor an expression: comparisons do not chain.
        errs("qfhdl 0.1; module M(){let c = n < 3 > 1;}");
        errs("qfhdl 0.1; module M(){let c = G<3>(q + 1);}");
    }

    #[test]
    fn statement_calls_take_generic_arguments() {
        let f = ok("qfhdl 0.1; module M(){Ghz<3>(q); adjoint U(a, b);}");
        let StmtKind::Call(c) = first_stmt(&f) else {
            panic!("expected a call")
        };
        assert!(matches!(
            c.generic_args[..],
            [GenericArg::Int(IntLit { value: 3, .. })]
        ));
        errs("qfhdl 0.1; module M(){Ghz<>(q);}");
        errs("qfhdl 0.1; module M(){let r = adjoint U(q);}");
    }

    #[test]
    fn revision4_error_items() {
        ok("qfhdl 0.1; fabric F { sites 2; connect 0 <-> 1; error cx = 0.01; }");
    }
}
