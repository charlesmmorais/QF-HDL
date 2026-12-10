//! OpenQASM 3.0 / 2.0 → QF-HDL circuit.
//!
//! Accepted: register declarations (`qubit`/`bit`, `qreg`/`creg`), standard
//! gates, user `gate` definitions (expanded), the `inv @` modifier, register
//! broadcasting, `measure` in both syntaxes, `reset`, `barrier`, `gphase`, and
//! `if`/`else` on classical bits. Everything else — classical computation,
//! loops, subroutines, timing, pulse-level code, other modifiers — is rejected
//! with the line and a hint, never dropped silently.

use std::collections::HashMap;
use std::f64::consts::{E, PI, TAU};

use qf_ir::{BinOp, CExpr, Circuit, GateKind, Op, OpKind, Output, QubitInfo, UnOp};
use serde::{Deserialize, Serialize};

use crate::lexer::{Tok, Token, lex};
use crate::stdgates;
use crate::{InteropError, Report};

/// A declared register.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Register {
    pub name: String,
    pub size: u32,
    /// Declared with a size (`qubit[2] q`) rather than as a scalar.
    pub array: bool,
    pub offset: u32,
    pub quantum: bool,
}

/// Result of an import.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Imported {
    pub version: String,
    pub circuit: Circuit,
    pub registers: Vec<Register>,
    pub report: Report,
}

/// A gate application on circuit qubits.
type Applied = (GateKind, Vec<f64>, Vec<u32>);

/// Maximum nesting of user gate definitions (guards against recursion).
const MAX_GATE_DEPTH: u32 = 64;
/// Largest register accepted.
const MAX_REGISTER: u64 = 1 << 16;

const UNSUPPORTED: &[(&str, &str)] = &[
    ("def", "subroutines"),
    ("defcal", "pulse-level calibrations"),
    ("cal", "pulse-level calibrations"),
    ("opaque", "opaque gates"),
    ("for", "loops"),
    ("while", "loops"),
    ("switch", "switch statements"),
    ("break", "loops"),
    ("continue", "loops"),
    ("return", "subroutines"),
    ("extern", "extern functions"),
    ("let", "aliases"),
    ("const", "classical constants"),
    ("int", "classical integers"),
    ("uint", "classical integers"),
    ("float", "classical floats"),
    ("angle", "classical angles"),
    ("bool", "classical booleans"),
    ("complex", "classical complex numbers"),
    ("array", "classical arrays"),
    ("duration", "timing"),
    ("stretch", "timing"),
    ("delay", "timing"),
    ("box", "timing boxes"),
    ("input", "runtime inputs"),
];

#[derive(Debug, Clone)]
enum PExpr {
    Num(f64),
    Var(String, u32, u32),
    Neg(Box<PExpr>),
    Bin(&'static str, Box<PExpr>, Box<PExpr>),
    Call(String, Box<PExpr>, u32, u32),
}

impl PExpr {
    fn eval(&self, env: &HashMap<String, f64>) -> Result<f64, InteropError> {
        Ok(match self {
            PExpr::Num(x) => *x,
            PExpr::Var(name, l, c) => match name.as_str() {
                "pi" | "π" => PI,
                "tau" | "τ" => TAU,
                "euler" | "ℇ" => E,
                n => *env.get(n).ok_or_else(|| {
                    InteropError::at(*l, *c, format!("unknown parameter `{n}`"))
                        .hint("only gate parameters and pi/tau/euler are constants here")
                })?,
            },
            PExpr::Neg(e) => -e.eval(env)?,
            PExpr::Bin(op, a, b) => {
                let (x, y) = (a.eval(env)?, b.eval(env)?);
                match *op {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    _ => x / y,
                }
            }
            PExpr::Call(f, a, l, c) => {
                let x = a.eval(env)?;
                match f.as_str() {
                    "sin" => x.sin(),
                    "cos" => x.cos(),
                    "tan" => x.tan(),
                    "arcsin" | "asin" => x.asin(),
                    "arccos" | "acos" => x.acos(),
                    "arctan" | "atan" => x.atan(),
                    "exp" => x.exp(),
                    "ln" => x.ln(),
                    "sqrt" => x.sqrt(),
                    other => {
                        return Err(InteropError::at(
                            *l,
                            *c,
                            format!("unsupported function `{other}`"),
                        ));
                    }
                }
            }
        })
    }
}

#[derive(Debug, Clone)]
struct GateCall {
    inv: bool,
    name: String,
    params: Vec<PExpr>,
    args: Vec<String>,
    line: u32,
    column: u32,
}

#[derive(Debug, Clone)]
struct GateDef {
    params: Vec<String>,
    qargs: Vec<String>,
    body: Vec<GateCall>,
}

struct Operand {
    name: String,
    index: Option<u64>,
    line: u32,
    column: u32,
}

struct Parser {
    toks: Vec<Token>,
    pos: usize,
    version: Option<String>,
    regs: Vec<Register>,
    gates: HashMap<String, GateDef>,
    circuit: Circuit,
    report: Report,
}

/// Import an OpenQASM 3.0 or 2.0 program as a circuit named `name`.
pub fn from_openqasm(src: &str, name: &str) -> Result<Imported, InteropError> {
    let mut p = Parser {
        toks: lex(src)?,
        pos: 0,
        version: None,
        regs: Vec::new(),
        gates: HashMap::new(),
        circuit: Circuit::new(name),
        report: Report::default(),
    };
    let mut ops = Vec::new();
    while p.peek() != &Tok::Eof {
        p.statement(&mut ops)?;
    }
    // QF-HDL closes every qubit explicitly; OpenQASM programs end implicitly.
    for q in 0..p.circuit.qubits.len() as u32 {
        ops.push(Op::new(OpKind::Discard { qubit: q }));
    }
    p.circuit.ops = ops;
    // The program's results are its declared classical registers, in order
    // (scratch bits of bare `measure q;` statements are not results).
    p.circuit.output = Output::Bits(
        p.regs
            .iter()
            .filter(|r| !r.quantum)
            .flat_map(|r| r.offset..r.offset + r.size)
            .collect(),
    );
    let version = p.version.clone().unwrap_or_else(|| {
        p.report
            .info(None, "no `OPENQASM` version line; read as OpenQASM 3.0");
        "3.0".into()
    });
    Ok(Imported {
        version,
        circuit: p.circuit,
        registers: p.regs,
        report: p.report,
    })
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, k: usize) -> &Tok {
        &self.toks[(self.pos + k).min(self.toks.len() - 1)].tok
    }

    fn here(&self) -> (u32, u32) {
        let t = &self.toks[self.pos];
        (t.line, t.column)
    }

    fn err(&self, msg: impl Into<String>) -> InteropError {
        let (l, c) = self.here();
        InteropError::at(l, c, msg)
    }

    fn bump(&mut self) -> Tok {
        let t = self.toks[self.pos].tok.clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, p: &str) -> bool {
        if matches!(self.peek(), Tok::P(x) if *x == p) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, p: &str) -> Result<(), InteropError> {
        if self.eat(p) {
            Ok(())
        } else {
            Err(self.err(format!("expected `{p}`, found {}", describe(self.peek()))))
        }
    }

    fn ident(&mut self) -> Result<String, InteropError> {
        match self.bump() {
            Tok::Ident(s) => Ok(s),
            t => {
                self.pos -= 1;
                Err(self.err(format!("expected a name, found {}", describe(&t))))
            }
        }
    }

    fn int(&mut self) -> Result<u64, InteropError> {
        match self.bump() {
            Tok::Int(n) => Ok(n),
            t => {
                self.pos -= 1;
                Err(self.err(format!("expected an integer, found {}", describe(&t))))
            }
        }
    }

    fn is_ident(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Ident(x) if x == s)
    }

    fn skip_line(&mut self) {
        let line = self.toks[self.pos].line;
        while self.peek() != &Tok::Eof && self.toks[self.pos].line == line {
            self.bump();
        }
    }

    // ── statements ──────────────────────────────────────────────────────────

    fn statement(&mut self, ops: &mut Vec<Op>) -> Result<(), InteropError> {
        let (line, col) = self.here();
        let word = match self.peek().clone() {
            Tok::Ident(w) => w,
            Tok::P("@") => {
                self.report.loss(Some(line), "annotation ignored");
                self.skip_line();
                return Ok(());
            }
            t => return Err(self.err(format!("expected a statement, found {}", describe(&t)))),
        };
        if let Some((_, what)) = UNSUPPORTED.iter().find(|(k, _)| *k == word) {
            return Err(InteropError::at(
                line,
                col,
                format!("`{word}`: {what} are outside the QF-HDL core"),
            )
            .hint(
                "unroll or compute it before exporting, or keep this part in the host framework",
            ));
        }
        match word.as_str() {
            "OPENQASM" => {
                self.bump();
                if self.version.is_some() || !self.circuit.qubits.is_empty() {
                    return Err(InteropError::at(
                        line,
                        col,
                        "`OPENQASM` must be the first statement",
                    ));
                }
                let v = match self.bump() {
                    Tok::Int(n) => n.to_string(),
                    Tok::Float(x) => format!("{x:.1}"),
                    t => {
                        return Err(self.err(format!("expected a version, found {}", describe(&t))));
                    }
                };
                if !v.starts_with('2') && !v.starts_with('3') {
                    return Err(InteropError::at(
                        line,
                        col,
                        format!("unsupported OpenQASM version {v}"),
                    ));
                }
                self.version = Some(v);
                self.expect(";")
            }
            "include" => {
                self.bump();
                let Tok::Str(file) = self.bump() else {
                    return Err(self.err("expected a file name"));
                };
                if !matches!(file.as_str(), "stdgates.inc" | "qelib1.inc") {
                    return Err(InteropError::at(line, col, format!("cannot include `{file}`"))
                        .hint("inline its gate definitions; only stdgates.inc and qelib1.inc are built in"));
                }
                self.expect(";")
            }
            "pragma" => {
                self.report.loss(Some(line), "pragma ignored");
                self.skip_line();
                Ok(())
            }
            "output" => {
                self.bump();
                if !self.is_ident("bit") && !self.is_ident("creg") {
                    return Err(self.err("only `output bit` declarations are supported"));
                }
                self.report.info(
                    Some(line),
                    "`output` declaration read as a classical register",
                );
                self.statement(ops)
            }
            "qubit" | "bit" => {
                self.bump();
                let size = if self.eat("[") {
                    let n = self.int()?;
                    self.expect("]")?;
                    Some(n)
                } else {
                    None
                };
                let name = self.ident()?;
                if self.eat("=") {
                    return Err(InteropError::at(
                        line,
                        col,
                        "initialized declarations are not supported",
                    ));
                }
                self.declare(&name, size, word == "qubit", line, col)?;
                self.expect(";")
            }
            "qreg" | "creg" => {
                self.bump();
                let name = self.ident()?;
                self.expect("[")?;
                let n = self.int()?;
                self.expect("]")?;
                self.declare(&name, Some(n), word == "qreg", line, col)?;
                self.expect(";")
            }
            "gate" => self.gate_def(),
            "measure" => {
                self.bump();
                let src = self.operand()?;
                if self.eat("->") {
                    let dst = self.operand()?;
                    self.expect(";")?;
                    self.measure(&src, &dst, ops)
                } else {
                    self.expect(";")?;
                    let qs = self.qubits(&src)?;
                    for q in qs {
                        let bit = self.circuit.bits.len() as u32;
                        self.circuit.bits.push(format!("_discarded_result{bit}"));
                        ops.push(Op::new(OpKind::Measure { qubit: q, bit }));
                    }
                    self.report.info(
                        Some(line),
                        "measurement without a target recorded in a scratch bit",
                    );
                    Ok(())
                }
            }
            "reset" => {
                self.bump();
                let o = self.operand()?;
                self.expect(";")?;
                for q in self.qubits(&o)? {
                    ops.push(Op::new(OpKind::Reset { qubit: q }));
                }
                Ok(())
            }
            "barrier" => {
                self.bump();
                while !self.eat(";") {
                    if self.peek() == &Tok::Eof {
                        return Err(self.err("expected `;`"));
                    }
                    self.bump();
                }
                self.report.info(Some(line), "`barrier` dropped: QF-HDL schedules from data dependencies; a barrier carries no semantics");
                Ok(())
            }
            "gphase" => {
                self.skip_to_semicolon()?;
                self.report.info(
                    Some(line),
                    "`gphase` dropped: a global phase is unobservable",
                );
                Ok(())
            }
            "if" => self.if_stmt(ops),
            "else" => Err(InteropError::at(line, col, "`else` without `if`")),
            _ if matches!(self.peek_at(1), Tok::P("=") | Tok::P("["))
                && self.is_register(&word) =>
            {
                self.assignment(ops)
            }
            _ => self.gate_stmt(ops),
        }
    }

    fn skip_to_semicolon(&mut self) -> Result<(), InteropError> {
        while !self.eat(";") {
            if self.peek() == &Tok::Eof {
                return Err(self.err("expected `;`"));
            }
            self.bump();
        }
        Ok(())
    }

    fn is_register(&self, name: &str) -> bool {
        self.regs.iter().any(|r| r.name == name)
    }

    fn declare(
        &mut self,
        name: &str,
        size: Option<u64>,
        quantum: bool,
        line: u32,
        col: u32,
    ) -> Result<(), InteropError> {
        if self.is_register(name) {
            return Err(InteropError::at(
                line,
                col,
                format!("`{name}` is declared twice"),
            ));
        }
        let n = size.unwrap_or(1);
        if n == 0 || n > MAX_REGISTER {
            return Err(InteropError::at(
                line,
                col,
                format!("register size {n} is out of range"),
            ));
        }
        let offset = if quantum {
            self.circuit.qubits.len()
        } else {
            self.circuit.bits.len()
        } as u32;
        for i in 0..n {
            let label = if size.is_some() {
                format!("{name}[{i}]")
            } else {
                name.to_owned()
            };
            if quantum {
                self.circuit.qubits.push(QubitInfo {
                    name: label,
                    port: None,
                    input: false,
                });
            } else {
                self.circuit.bits.push(label);
            }
        }
        self.regs.push(Register {
            name: name.into(),
            size: n as u32,
            array: size.is_some(),
            offset,
            quantum,
        });
        Ok(())
    }

    fn operand(&mut self) -> Result<Operand, InteropError> {
        let (line, column) = self.here();
        let name = self.ident()?;
        let index = if self.eat("[") {
            let i = self.int()?;
            self.expect("]")?;
            Some(i)
        } else {
            None
        };
        Ok(Operand {
            name,
            index,
            line,
            column,
        })
    }

    fn resolve(&self, o: &Operand, quantum: bool) -> Result<Vec<u32>, InteropError> {
        let kind = if quantum { "qubit" } else { "bit" };
        let r = self.regs.iter().find(|r| r.name == o.name).ok_or_else(|| {
            InteropError::at(o.line, o.column, format!("unknown register `{}`", o.name))
        })?;
        if r.quantum != quantum {
            return Err(InteropError::at(
                o.line,
                o.column,
                format!("`{}` is not a {kind} register", o.name),
            ));
        }
        match o.index {
            None => Ok((r.offset..r.offset + r.size).collect()),
            Some(i) if i < u64::from(r.size) => Ok(vec![r.offset + i as u32]),
            Some(i) => Err(InteropError::at(
                o.line,
                o.column,
                format!("index {i} is out of range for `{}[{}]`", o.name, r.size),
            )),
        }
    }

    fn qubits(&self, o: &Operand) -> Result<Vec<u32>, InteropError> {
        self.resolve(o, true)
    }

    fn measure(
        &mut self,
        src: &Operand,
        dst: &Operand,
        ops: &mut Vec<Op>,
    ) -> Result<(), InteropError> {
        let qs = self.qubits(src)?;
        let bs = self.resolve(dst, false)?;
        if qs.len() != bs.len() {
            return Err(InteropError::at(
                src.line,
                src.column,
                format!("measuring {} qubit(s) into {} bit(s)", qs.len(), bs.len()),
            ));
        }
        for (q, b) in qs.into_iter().zip(bs) {
            ops.push(Op::new(OpKind::Measure { qubit: q, bit: b }));
        }
        Ok(())
    }

    fn assignment(&mut self, ops: &mut Vec<Op>) -> Result<(), InteropError> {
        let dst = self.operand()?;
        self.expect("=")?;
        if !self.is_ident("measure") {
            return Err(self
                .err("only `bits = measure qubits;` assignments are supported")
                .hint("classical computation is outside the QF-HDL core"));
        }
        self.bump();
        let src = self.operand()?;
        self.expect(";")?;
        self.measure(&src, &dst, ops)
    }

    fn block_or_stmt(&mut self, ops: &mut Vec<Op>) -> Result<(), InteropError> {
        if self.eat("{") {
            while !self.eat("}") {
                if self.peek() == &Tok::Eof {
                    return Err(self.err("expected `}`"));
                }
                self.statement(ops)?;
            }
            Ok(())
        } else {
            self.statement(ops)
        }
    }

    fn if_stmt(&mut self, ops: &mut Vec<Op>) -> Result<(), InteropError> {
        self.bump();
        self.expect("(")?;
        let cond = self.cond_or()?;
        self.expect(")")?;
        let mut then_ops = Vec::new();
        self.block_or_stmt(&mut then_ops)?;
        let mut else_ops = Vec::new();
        if self.is_ident("else") {
            self.bump();
            self.block_or_stmt(&mut else_ops)?;
        }
        ops.push(Op::new(OpKind::If {
            cond,
            then_ops,
            else_ops,
        }));
        Ok(())
    }

    fn cond_or(&mut self) -> Result<CExpr, InteropError> {
        let mut a = self.cond_and()?;
        while self.eat("||") {
            let b = self.cond_and()?;
            a = CExpr::Binary {
                op: BinOp::Or,
                a: Box::new(a),
                b: Box::new(b),
            };
        }
        Ok(a)
    }

    fn cond_and(&mut self) -> Result<CExpr, InteropError> {
        let mut a = self.cond_unary()?;
        while self.eat("&&") {
            let b = self.cond_unary()?;
            a = CExpr::Binary {
                op: BinOp::And,
                a: Box::new(a),
                b: Box::new(b),
            };
        }
        Ok(a)
    }

    fn cond_unary(&mut self) -> Result<CExpr, InteropError> {
        if self.eat("!") {
            let e = self.cond_unary()?;
            return Ok(CExpr::Unary {
                op: UnOp::Not,
                e: Box::new(e),
            });
        }
        let a = self.cond_primary()?;
        let op = match self.peek() {
            Tok::P("==") => BinOp::Eq,
            Tok::P("!=") => BinOp::Ne,
            Tok::P("<=") => BinOp::Le,
            Tok::P(">=") => BinOp::Ge,
            Tok::P("<") => BinOp::Lt,
            Tok::P(">") => BinOp::Gt,
            _ => return Ok(a),
        };
        self.bump();
        let b = self.cond_primary()?;
        Ok(CExpr::Binary {
            op,
            a: Box::new(a),
            b: Box::new(b),
        })
    }

    fn cond_primary(&mut self) -> Result<CExpr, InteropError> {
        match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                Ok(CExpr::Int {
                    v: i64::try_from(v).map_err(|_| self.err("integer out of range"))?,
                })
            }
            Tok::Ident(w) if w == "true" || w == "false" => {
                self.bump();
                Ok(CExpr::Bool { v: w == "true" })
            }
            Tok::P("(") => {
                self.bump();
                let e = self.cond_or()?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::Ident(_) => {
                let o = self.operand()?;
                let bits = self.resolve(&o, false)?;
                let reg = self
                    .regs
                    .iter()
                    .find(|r| r.name == o.name)
                    .expect("resolved");
                Ok(if o.index.is_none() && reg.array {
                    CExpr::Reg { bits }
                } else {
                    CExpr::Bit { bit: bits[0] }
                })
            }
            t => Err(self.err(format!("expected a condition, found {}", describe(&t)))),
        }
    }

    // ── gates ───────────────────────────────────────────────────────────────

    fn param_list(&mut self) -> Result<Vec<PExpr>, InteropError> {
        let mut out = Vec::new();
        if self.eat("(") && !self.eat(")") {
            loop {
                out.push(self.pexpr()?);
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        Ok(out)
    }

    fn pexpr(&mut self) -> Result<PExpr, InteropError> {
        let mut a = self.pterm()?;
        loop {
            let op = match self.peek() {
                Tok::P("+") => "+",
                Tok::P("-") => "-",
                _ => return Ok(a),
            };
            self.bump();
            let b = self.pterm()?;
            a = PExpr::Bin(op, Box::new(a), Box::new(b));
        }
    }

    fn pterm(&mut self) -> Result<PExpr, InteropError> {
        let mut a = self.pfactor()?;
        loop {
            let op = match self.peek() {
                Tok::P("*") => "*",
                Tok::P("/") => "/",
                _ => return Ok(a),
            };
            self.bump();
            let b = self.pfactor()?;
            a = PExpr::Bin(op, Box::new(a), Box::new(b));
        }
    }

    fn pfactor(&mut self) -> Result<PExpr, InteropError> {
        let (l, c) = self.here();
        match self.bump() {
            Tok::P("-") => Ok(PExpr::Neg(Box::new(self.pfactor()?))),
            Tok::P("+") => self.pfactor(),
            Tok::P("(") => {
                let e = self.pexpr()?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::Int(n) => Ok(PExpr::Num(n as f64)),
            Tok::Float(x) => Ok(PExpr::Num(x)),
            Tok::Ident(name) => {
                if self.eat("(") {
                    let arg = self.pexpr()?;
                    self.expect(")")?;
                    Ok(PExpr::Call(name, Box::new(arg), l, c))
                } else {
                    Ok(PExpr::Var(name, l, c))
                }
            }
            t => {
                self.pos -= 1;
                Err(self.err(format!("expected a number, found {}", describe(&t))))
            }
        }
    }

    fn modifiers(&mut self) -> Result<bool, InteropError> {
        let mut inv = false;
        while let Tok::Ident(w) = self.peek().clone() {
            if !matches!(self.peek_at(1), Tok::P("@") | Tok::P("("))
                || !matches!(w.as_str(), "inv" | "ctrl" | "negctrl" | "pow")
            {
                break;
            }
            if w != "inv" {
                return Err(self
                    .err(format!("gate modifier `{w} @` is not supported"))
                    .hint("decompose the controlled or powered gate before export"));
            }
            self.bump();
            self.expect("@")?;
            inv = !inv;
        }
        Ok(inv)
    }

    fn gate_def(&mut self) -> Result<(), InteropError> {
        let (line, _) = self.here();
        self.bump();
        let name = self.ident()?;
        let mut params = Vec::new();
        if self.eat("(") && !self.eat(")") {
            loop {
                params.push(self.ident()?);
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let mut qargs = vec![self.ident()?];
        while self.eat(",") {
            qargs.push(self.ident()?);
        }
        self.expect("{")?;
        let mut body = Vec::new();
        while !self.eat("}") {
            let (l, c) = self.here();
            if self.is_ident("barrier") {
                self.skip_to_semicolon()?;
                continue;
            }
            if self.is_ident("gphase") {
                self.skip_to_semicolon()?;
                continue;
            }
            let inv = self.modifiers()?;
            let gname = self.ident()?;
            let gparams = self.param_list()?;
            let mut args = vec![self.ident()?];
            while self.eat(",") {
                args.push(self.ident()?);
            }
            self.expect(";")?;
            for a in &args {
                if !qargs.contains(a) {
                    return Err(InteropError::at(
                        l,
                        c,
                        format!("`{a}` is not a qubit argument of `{name}`"),
                    ));
                }
            }
            body.push(GateCall {
                inv,
                name: gname,
                params: gparams,
                args,
                line: l,
                column: c,
            });
        }
        if self.gates.contains_key(&name) || stdgates::signature(&name).is_some() {
            self.report.info(
                Some(line),
                format!("user definition of `{name}` overrides the standard gate"),
            );
        }
        self.gates.insert(
            name,
            GateDef {
                params,
                qargs,
                body,
            },
        );
        Ok(())
    }

    fn gate_stmt(&mut self, ops: &mut Vec<Op>) -> Result<(), InteropError> {
        let (line, col) = self.here();
        let inv = self.modifiers()?;
        let name = self.ident()?;
        let params = self.param_list()?;
        let mut lists = vec![];
        loop {
            let o = self.operand()?;
            lists.push(self.qubits(&o)?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")?;
        let empty = HashMap::new();
        let values = params
            .iter()
            .map(|p| p.eval(&empty))
            .collect::<Result<Vec<_>, _>>()?;
        let width = lists.iter().map(Vec::len).max().unwrap_or(1);
        if lists.iter().any(|l| l.len() != 1 && l.len() != width) {
            return Err(InteropError::at(
                line,
                col,
                "registers of different sizes cannot be broadcast together",
            ));
        }
        let call = GateCall {
            inv,
            name,
            params: vec![],
            args: vec![],
            line,
            column: col,
        };
        for i in 0..width {
            let qs: Vec<u32> = lists
                .iter()
                .map(|l| if l.len() == 1 { l[0] } else { l[i] })
                .collect();
            let mut seen = qs.clone();
            seen.sort_unstable();
            if seen.windows(2).any(|w| w[0] == w[1]) {
                return Err(InteropError::at(
                    line,
                    col,
                    format!("`{}` is applied to the same qubit twice", call.name),
                ));
            }
            for (g, p, q) in self.expand(&call, &values, &qs, 0)? {
                ops.push(Op::gate_p(g, p, q));
            }
        }
        Ok(())
    }

    fn expand(
        &mut self,
        call: &GateCall,
        params: &[f64],
        qubits: &[u32],
        depth: u32,
    ) -> Result<Vec<Applied>, InteropError> {
        if depth > MAX_GATE_DEPTH {
            return Err(InteropError::at(
                call.line,
                call.column,
                format!("gate `{}` is defined recursively", call.name),
            ));
        }
        let mut seq = if let Some(def) = self.gates.get(&call.name).cloned() {
            if def.params.len() != params.len() || def.qargs.len() != qubits.len() {
                return Err(InteropError::at(
                    call.line,
                    call.column,
                    format!(
                        "`{}` takes {} parameter(s) and {} qubit(s)",
                        call.name,
                        def.params.len(),
                        def.qargs.len()
                    ),
                ));
            }
            let env: HashMap<String, f64> = def
                .params
                .iter()
                .cloned()
                .zip(params.iter().copied())
                .collect();
            let qmap: HashMap<&str, u32> = def
                .qargs
                .iter()
                .map(String::as_str)
                .zip(qubits.iter().copied())
                .collect();
            let mut out = Vec::new();
            for inner in &def.body {
                let vals = inner
                    .params
                    .iter()
                    .map(|p| p.eval(&env))
                    .collect::<Result<Vec<_>, _>>()?;
                let qs: Vec<u32> = inner.args.iter().map(|a| qmap[a.as_str()]).collect();
                out.extend(self.expand(inner, &vals, &qs, depth + 1)?);
            }
            out
        } else {
            let Some((arity, nparams)) = stdgates::signature(&call.name) else {
                return Err(InteropError::at(
                    call.line,
                    call.column,
                    format!("unknown gate `{}`", call.name),
                )
                .hint("define it with `gate`, or include stdgates.inc / qelib1.inc"));
            };
            if arity != qubits.len() || nparams != params.len() {
                return Err(InteropError::at(
                    call.line,
                    call.column,
                    format!(
                        "`{}` takes {nparams} parameter(s) and {arity} qubit(s)",
                        call.name
                    ),
                ));
            }
            let steps =
                stdgates::realize(&call.name, params).expect("signature implies realization");
            if steps.len() != 1 || stdgates::up_to_phase(&call.name) {
                self.report.info(
                    Some(call.line),
                    format!(
                        "`{}` realized with QF-HDL core gates (identical up to global phase)",
                        call.name
                    ),
                );
            }
            steps
                .into_iter()
                .map(|(g, p, q)| (g, p, q.into_iter().map(|i| qubits[i]).collect()))
                .collect()
        };
        if call.inv {
            seq.reverse();
            for (g, p, _) in &mut seq {
                let (ag, ap) = g.adjoint(p);
                *g = ag;
                *p = ap;
            }
        }
        Ok(seq)
    }
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(n) => format!("`{n}`"),
        Tok::Float(x) => format!("`{x}`"),
        Tok::Str(s) => format!("\"{s}\""),
        Tok::P(p) => format!("`{p}`"),
        Tok::Eof => "end of file".into(),
    }
}
