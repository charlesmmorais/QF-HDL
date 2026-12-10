//! Linear SSA form of QF-IR (manuscript §6.2).
//!
//! Every quantum value (`%qN`) is defined exactly once and **consumed exactly
//! once**: by an instruction, a `yield`, or the final `return`. Classical bits
//! (`%bN`) are ordinary SSA values and may be read any number of times.
//!
//! ```text
//! func @Bell() -> (bit, bit) {
//!   %q0, %q1 = q.alloc 2
//!   %q2 = q.h %q0
//!   %q3, %q4 = q.cx %q2, %q1
//!   %b0, %q5 = q.measure_z %q3
//!   %b1, %q6 = q.measure_z %q4
//!   q.discard %q5
//!   q.discard %q6
//!   return %b0, %b1
//! }
//! ```
//!
//! Classical control is a structured region whose blocks are *isolated from
//! above* for quantum values: every qubit a branch touches enters as a block
//! argument and leaves through `yield`, so linearity is checked locally.
//!
//! This module provides lowering from [`Circuit`], a printer, a parser for the
//! textual form (round-trip tested) and an independent [`verify`] pass.

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Write as _};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::circuit::{BinOp, CExpr, Circuit, GateKind, OpKind, Output, UnOp};

// ─────────────────────────────────────────────────────────────────────────────
// Values
// ─────────────────────────────────────────────────────────────────────────────

/// A linear quantum SSA value (`%qN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct QVal(pub u32);

/// A classical bit SSA value (`%bN`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BVal(pub u32);

impl fmt::Display for QVal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "%q{}", self.0)
    }
}
impl fmt::Display for BVal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "%b{}", self.0)
    }
}

/// A returned value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ret {
    Q(QVal),
    B(BVal),
}

impl fmt::Display for Ret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ret::Q(q) => q.fmt(f),
            Ret::B(b) => b.fmt(f),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Instructions
// ─────────────────────────────────────────────────────────────────────────────

/// A region block: quantum arguments, body, quantum yields.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Block {
    pub args: Vec<QVal>,
    pub body: Vec<Instr>,
    pub yields: Vec<QVal>,
}

/// One SSA instruction. Conditions inside [`Instr::If`] use [`CExpr`] whose
/// `Bit`/`Reg` indices are [`BVal`] numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "i", rename_all = "snake_case")]
pub enum Instr {
    Alloc {
        results: Vec<QVal>,
    },
    Gate {
        gate: GateKind,
        params: Vec<f64>,
        args: Vec<QVal>,
        results: Vec<QVal>,
    },
    MeasureZ {
        arg: QVal,
        bit: BVal,
        result: QVal,
    },
    Reset {
        arg: QVal,
        result: QVal,
    },
    Discard {
        arg: QVal,
    },
    If {
        cond: CExpr,
        args: Vec<QVal>,
        then_block: Block,
        else_block: Block,
        results: Vec<QVal>,
    },
}

/// A function in linear SSA form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Func {
    pub name: String,
    pub params: Vec<QVal>,
    pub body: Vec<Instr>,
    pub rets: Vec<Ret>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Lowering from Circuit
// ─────────────────────────────────────────────────────────────────────────────

/// Errors raised while lowering a [`Circuit`] into SSA.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LowerError {
    #[error("qubit `{0}` is used after it was discarded")]
    UseAfterDiscard(String),
    #[error("branches of a conditional leave qubit `{0}` in different ownership states")]
    BranchMismatch(String),
    #[error("returned qubit `{0}` is not alive at the end of the module")]
    DeadReturn(String),
    #[error("operation references qubit index {0}, which does not exist")]
    UnknownQubit(u32),
}

struct Lowerer<'c> {
    circuit: &'c Circuit,
    next_q: u32,
}

impl Lowerer<'_> {
    fn fresh(&mut self) -> QVal {
        let v = QVal(self.next_q);
        self.next_q += 1;
        v
    }

    fn name(&self, q: u32) -> String {
        self.circuit
            .qubits
            .get(q as usize)
            .map_or_else(|| format!("q{q}"), |i| i.name.clone())
    }

    fn take(&self, cur: &mut [Option<QVal>], q: u32) -> Result<QVal, LowerError> {
        let slot = cur.get_mut(q as usize).ok_or(LowerError::UnknownQubit(q))?;
        slot.take()
            .ok_or_else(|| LowerError::UseAfterDiscard(self.name(q)))
    }

    fn lower_ops(
        &mut self,
        ops: &[crate::circuit::Op],
        cur: &mut [Option<QVal>],
        out: &mut Vec<Instr>,
    ) -> Result<(), LowerError> {
        for op in ops {
            match &op.kind {
                OpKind::Gate {
                    gate,
                    params,
                    qubits,
                } => {
                    let mut args = Vec::with_capacity(qubits.len());
                    for q in qubits {
                        args.push(self.take(cur, *q)?);
                    }
                    let results: Vec<QVal> = qubits.iter().map(|_| self.fresh()).collect();
                    for (q, r) in qubits.iter().zip(&results) {
                        cur[*q as usize] = Some(*r);
                    }
                    out.push(Instr::Gate {
                        gate: *gate,
                        params: params.clone(),
                        args,
                        results,
                    });
                }
                OpKind::Measure { qubit, bit } => {
                    let arg = self.take(cur, *qubit)?;
                    let result = self.fresh();
                    cur[*qubit as usize] = Some(result);
                    out.push(Instr::MeasureZ {
                        arg,
                        bit: BVal(*bit),
                        result,
                    });
                }
                OpKind::Reset { qubit } => {
                    let arg = self.take(cur, *qubit)?;
                    let result = self.fresh();
                    cur[*qubit as usize] = Some(result);
                    out.push(Instr::Reset { arg, result });
                }
                OpKind::Discard { qubit } => {
                    let arg = self.take(cur, *qubit)?;
                    out.push(Instr::Discard { arg });
                }
                // Reconfiguration acts on the fabric, not on quantum values.
                OpKind::Configure { .. } => {}
                OpKind::If {
                    cond,
                    then_ops,
                    else_ops,
                } => {
                    let mut touched = Vec::new();
                    collect_touched(then_ops, &mut touched);
                    collect_touched(else_ops, &mut touched);
                    touched.sort_unstable();
                    touched.dedup();

                    let mut args = Vec::with_capacity(touched.len());
                    for q in &touched {
                        args.push(self.take(cur, *q)?);
                    }
                    let then_block = self.lower_branch(then_ops, &touched, cur.len())?;
                    let else_block = self.lower_branch(else_ops, &touched, cur.len())?;
                    let results: Vec<QVal> = touched.iter().map(|_| self.fresh()).collect();
                    for (q, r) in touched.iter().zip(&results) {
                        cur[*q as usize] = Some(*r);
                    }
                    out.push(Instr::If {
                        cond: cond.clone(),
                        args,
                        then_block,
                        else_block,
                        results,
                    });
                }
            }
        }
        Ok(())
    }

    fn lower_branch(
        &mut self,
        ops: &[crate::circuit::Op],
        touched: &[u32],
        width: usize,
    ) -> Result<Block, LowerError> {
        let mut local: Vec<Option<QVal>> = vec![None; width];
        let mut block = Block::default();
        for q in touched {
            let a = self.fresh();
            block.args.push(a);
            local[*q as usize] = Some(a);
        }
        self.lower_ops(ops, &mut local, &mut block.body)?;
        for q in touched {
            let v = local[*q as usize].ok_or_else(|| LowerError::BranchMismatch(self.name(*q)))?;
            block.yields.push(v);
        }
        Ok(block)
    }
}

fn collect_touched(ops: &[crate::circuit::Op], out: &mut Vec<u32>) {
    for op in ops {
        match &op.kind {
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                collect_touched(then_ops, out);
                collect_touched(else_ops, out);
            }
            OpKind::Configure { .. } => {}
            k => out.extend(k.qubits()),
        }
    }
}

/// Lower an elaborated circuit to linear SSA.
///
/// Input qubits become function parameters; allocated qubits are introduced by a
/// single leading `q.alloc`. Qubits not returned must have been discarded.
pub fn lower(circuit: &Circuit) -> Result<Func, LowerError> {
    let mut l = Lowerer { circuit, next_q: 0 };
    let n = circuit.qubits.len();
    let mut cur: Vec<Option<QVal>> = vec![None; n];
    let mut params = Vec::new();
    for (i, q) in circuit.qubits.iter().enumerate() {
        if q.input {
            let v = l.fresh();
            params.push(v);
            cur[i] = Some(v);
        }
    }
    let mut body = Vec::new();
    let allocated: Vec<usize> = (0..n).filter(|i| !circuit.qubits[*i].input).collect();
    if !allocated.is_empty() {
        let results: Vec<QVal> = allocated.iter().map(|_| l.fresh()).collect();
        for (i, r) in allocated.iter().zip(&results) {
            cur[*i] = Some(*r);
        }
        body.push(Instr::Alloc { results });
    }
    l.lower_ops(&circuit.ops, &mut cur, &mut body)?;
    let rets = match &circuit.output {
        Output::None => vec![],
        Output::Bits(bits) => bits.iter().map(|b| Ret::B(BVal(*b))).collect(),
        Output::Qubits(qs) => {
            let mut v = Vec::with_capacity(qs.len());
            for q in qs {
                let val = cur
                    .get_mut(*q as usize)
                    .ok_or(LowerError::UnknownQubit(*q))?
                    .take()
                    .ok_or_else(|| LowerError::DeadReturn(l.name(*q)))?;
                v.push(Ret::Q(val));
            }
            v
        }
    };
    Ok(Func {
        name: circuit.name.clone(),
        params,
        body,
        rets,
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// Verifier
// ─────────────────────────────────────────────────────────────────────────────

/// A linearity or well-formedness violation found by [`verify`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SsaError {
    #[error("{0} is defined more than once")]
    Redefined(String),
    #[error("{0} is used but not defined in this scope")]
    Undefined(String),
    #[error("{0} is consumed more than once (linear value duplicated)")]
    Reused(QVal),
    #[error("{0} is captured from an enclosing scope; pass it as a region argument")]
    Captured(QVal),
    #[error("{0} is never consumed (unaccounted qubit)")]
    Leaked(QVal),
    #[error("{0} appears twice as an operand of the same instruction (aliasing)")]
    Aliased(QVal),
    #[error(
        "`{gate}` expects {expected} operand(s) and {expected} result(s), found {args} and {results}"
    )]
    Arity {
        gate: GateKind,
        expected: usize,
        args: usize,
        results: usize,
    },
    #[error("`{gate}` expects {expected} parameter(s), found {found}")]
    Params {
        gate: GateKind,
        expected: usize,
        found: usize,
    },
    #[error(
        "conditional region arity mismatch: {args} args, then {then_args}/{then_yields}, else {else_args}/{else_yields}, {results} results"
    )]
    RegionArity {
        args: usize,
        then_args: usize,
        then_yields: usize,
        else_args: usize,
        else_yields: usize,
        results: usize,
    },
}

#[derive(Default)]
struct Scope {
    live: HashSet<QVal>,
    bits: HashSet<BVal>,
}

struct Verifier {
    defined_q: HashSet<QVal>,
    defined_b: HashSet<BVal>,
    errors: Vec<SsaError>,
}

impl Verifier {
    fn def_q(&mut self, scope: &mut Scope, v: QVal) {
        if !self.defined_q.insert(v) {
            self.errors.push(SsaError::Redefined(v.to_string()));
        }
        scope.live.insert(v);
    }

    fn def_b(&mut self, scopes: &mut [Scope], v: BVal) {
        if !self.defined_b.insert(v) {
            self.errors.push(SsaError::Redefined(v.to_string()));
        }
        if let Some(s) = scopes.last_mut() {
            s.bits.insert(v);
        }
    }

    fn consume_in(&mut self, scopes: &mut [Scope], v: QVal) {
        let (inner, outer) = scopes.split_last_mut().expect("scope stack is never empty");
        if inner.live.remove(&v) {
            return;
        }
        if outer.iter().any(|s| s.live.contains(&v)) {
            self.errors.push(SsaError::Captured(v));
        } else if self.defined_q.contains(&v) {
            self.errors.push(SsaError::Reused(v));
        } else {
            self.errors.push(SsaError::Undefined(v.to_string()));
        }
    }

    fn check_bits(&mut self, scopes: &[Scope], cond: &CExpr) {
        let mut read = Vec::new();
        cond.bits_read(&mut read);
        for b in read {
            let bv = BVal(b);
            if !scopes.iter().any(|s| s.bits.contains(&bv)) {
                self.errors.push(SsaError::Undefined(bv.to_string()));
            }
        }
    }

    fn check_alias(&mut self, args: &[QVal]) {
        let mut seen = HashSet::new();
        for a in args {
            if !seen.insert(*a) {
                self.errors.push(SsaError::Aliased(*a));
            }
        }
    }

    fn block(&mut self, scopes: &mut Vec<Scope>, body: &[Instr]) {
        for ins in body {
            self.instr(scopes, ins);
        }
    }

    fn instr(&mut self, scopes: &mut Vec<Scope>, ins: &Instr) {
        let depth = scopes.len() - 1;
        match ins {
            Instr::Alloc { results } => {
                for r in results {
                    self.def_q(&mut scopes[depth], *r);
                }
            }
            Instr::Gate {
                gate,
                params,
                args,
                results,
            } => {
                if args.len() != gate.arity() || results.len() != gate.arity() {
                    self.errors.push(SsaError::Arity {
                        gate: *gate,
                        expected: gate.arity(),
                        args: args.len(),
                        results: results.len(),
                    });
                }
                if params.len() != gate.num_params() {
                    self.errors.push(SsaError::Params {
                        gate: *gate,
                        expected: gate.num_params(),
                        found: params.len(),
                    });
                }
                self.check_alias(args);
                for a in args {
                    self.consume_in(scopes, *a);
                }
                for r in results {
                    self.def_q(&mut scopes[depth], *r);
                }
            }
            Instr::MeasureZ { arg, bit, result } => {
                self.consume_in(scopes, *arg);
                self.def_b(scopes, *bit);
                self.def_q(&mut scopes[depth], *result);
            }
            Instr::Reset { arg, result } => {
                self.consume_in(scopes, *arg);
                self.def_q(&mut scopes[depth], *result);
            }
            Instr::Discard { arg } => self.consume_in(scopes, *arg),
            Instr::If {
                cond,
                args,
                then_block,
                else_block,
                results,
            } => {
                self.check_bits(scopes, cond);
                let n = args.len();
                if [
                    then_block.args.len(),
                    then_block.yields.len(),
                    else_block.args.len(),
                    else_block.yields.len(),
                    results.len(),
                ]
                .iter()
                .any(|&k| k != n)
                {
                    self.errors.push(SsaError::RegionArity {
                        args: n,
                        then_args: then_block.args.len(),
                        then_yields: then_block.yields.len(),
                        else_args: else_block.args.len(),
                        else_yields: else_block.yields.len(),
                        results: results.len(),
                    });
                }
                self.check_alias(args);
                for a in args {
                    self.consume_in(scopes, *a);
                }
                for blk in [then_block, else_block] {
                    scopes.push(Scope::default());
                    let inner = scopes.len() - 1;
                    for a in &blk.args {
                        self.def_q(&mut scopes[inner], *a);
                    }
                    self.block(scopes, &blk.body);
                    self.check_alias(&blk.yields);
                    for y in &blk.yields {
                        self.consume_in(scopes, *y);
                    }
                    let leaked: Vec<QVal> = {
                        let mut v: Vec<QVal> = scopes[inner].live.iter().copied().collect();
                        v.sort();
                        v
                    };
                    self.errors.extend(leaked.into_iter().map(SsaError::Leaked));
                    scopes.pop();
                }
                for r in results {
                    self.def_q(&mut scopes[depth], *r);
                }
            }
        }
    }
}

/// Verify linear SSA well-formedness. Returns every violation found.
///
/// This verifier deliberately shares no code with lowering: it re-derives
/// liveness from the instruction stream alone.
pub fn verify(f: &Func) -> Result<(), Vec<SsaError>> {
    let mut v = Verifier {
        defined_q: HashSet::new(),
        defined_b: HashSet::new(),
        errors: Vec::new(),
    };
    let mut scopes = vec![Scope::default()];
    for p in &f.params {
        v.def_q(&mut scopes[0], *p);
    }
    v.block(&mut scopes, &f.body);
    for r in &f.rets {
        match r {
            Ret::Q(q) => v.consume_in(&mut scopes, *q),
            Ret::B(b) => {
                if !scopes[0].bits.contains(b) {
                    v.errors.push(SsaError::Undefined(b.to_string()));
                }
            }
        }
    }
    let mut leaked: Vec<QVal> = scopes[0].live.iter().copied().collect();
    leaked.sort();
    v.errors.extend(leaked.into_iter().map(SsaError::Leaked));
    if v.errors.is_empty() {
        Ok(())
    } else {
        Err(v.errors)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Printer
// ─────────────────────────────────────────────────────────────────────────────

fn join<T: fmt::Display>(items: &[T]) -> String {
    let mut s = String::new();
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        let _ = write!(s, "{it}");
    }
    s
}

fn render_cond(e: &CExpr) -> String {
    match e {
        CExpr::Int { v } => v.to_string(),
        CExpr::Bool { v } => v.to_string(),
        CExpr::Bit { bit } => BVal(*bit).to_string(),
        CExpr::Reg { bits } => {
            let v: Vec<BVal> = bits.iter().map(|b| BVal(*b)).collect();
            format!("[{}]", join(&v))
        }
        CExpr::Unary { op, e } => match op {
            UnOp::Neg => format!("-{}", render_cond(e)),
            UnOp::Not => format!("!{}", render_cond(e)),
        },
        CExpr::Binary { op, a, b } => {
            format!("({} {} {})", render_cond(a), op.symbol(), render_cond(b))
        }
    }
}

fn print_body(out: &mut String, body: &[Instr], indent: usize) {
    let pad = "  ".repeat(indent);
    for ins in body {
        match ins {
            Instr::Alloc { results } => {
                let _ = writeln!(out, "{pad}{} = q.alloc {}", join(results), results.len());
            }
            Instr::Gate {
                gate,
                params,
                args,
                results,
            } => {
                let ps = if params.is_empty() {
                    String::new()
                } else {
                    // `{:?}` on f64 is the shortest round-trip representation.
                    let p: Vec<String> = params.iter().map(|x| format!("{x:?}")).collect();
                    format!("({})", p.join(", "))
                };
                let _ = writeln!(out, "{pad}{} = q.{gate}{ps} {}", join(results), join(args));
            }
            Instr::MeasureZ { arg, bit, result } => {
                let _ = writeln!(out, "{pad}{bit}, {result} = q.measure_z {arg}");
            }
            Instr::Reset { arg, result } => {
                let _ = writeln!(out, "{pad}{result} = q.reset {arg}");
            }
            Instr::Discard { arg } => {
                let _ = writeln!(out, "{pad}q.discard {arg}");
            }
            Instr::If {
                cond,
                args,
                then_block,
                else_block,
                results,
            } => {
                let lhs = if results.is_empty() {
                    String::new()
                } else {
                    format!("{} = ", join(results))
                };
                let _ = writeln!(
                    out,
                    "{pad}{lhs}q.if {} [{}] {{",
                    render_cond(cond),
                    join(args)
                );
                print_block(out, then_block, indent);
                let _ = writeln!(out, "{pad}}} else {{");
                print_block(out, else_block, indent);
                let _ = writeln!(out, "{pad}}}");
            }
        }
    }
}

fn print_block(out: &mut String, b: &Block, indent: usize) {
    let pad = "  ".repeat(indent);
    let _ = writeln!(out, "{pad}^({}):", join(&b.args));
    print_body(out, &b.body, indent + 1);
    let _ = writeln!(out, "{pad}  yield {}", join(&b.yields));
}

impl fmt::Display for Func {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let params: Vec<String> = self.params.iter().map(|p| format!("{p}: qubit")).collect();
        let tys: Vec<&str> = self
            .rets
            .iter()
            .map(|r| match r {
                Ret::Q(_) => "qubit",
                Ret::B(_) => "bit",
            })
            .collect();
        let mut out = String::new();
        let _ = writeln!(
            out,
            "func @{}({}) -> ({}) {{",
            self.name,
            params.join(", "),
            tys.join(", ")
        );
        print_body(&mut out, &self.body, 1);
        if self.rets.is_empty() {
            let _ = writeln!(out, "  return");
        } else {
            let _ = writeln!(out, "  return {}", join(&self.rets));
        }
        out.push_str("}\n");
        f.write_str(&out)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Parser
// ─────────────────────────────────────────────────────────────────────────────

/// Error while parsing the textual SSA form.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("SSA parse error at line {line}: {message}")]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Q(u32),
    B(u32),
    Ident(String),
    Global(String),
    Num(f64),
    Int(i64),
    Sym(&'static str),
}

const SYMBOLS: [&str; 22] = [
    "->", "==", "!=", "<=", ">=", "&&", "||", "=", ",", "(", ")", "[", "]", "{", "}", "^", ":",
    "<", ">", "!", "+", "-",
];

fn lex(src: &str) -> Result<Vec<(Tok, usize)>, ParseError> {
    let mut toks = Vec::new();
    for (ln, raw) in src.lines().enumerate() {
        let line = ln + 1;
        let text = raw.split("//").next().unwrap_or("");
        let bytes = text.as_bytes();
        let mut i = 0;
        let err = |m: String| ParseError { line, message: m };
        while i < bytes.len() {
            let c = bytes[i] as char;
            if c.is_whitespace() {
                i += 1;
                continue;
            }
            if c == '%' {
                let kind = bytes.get(i + 1).copied().map(char::from);
                let start = i + 2;
                let mut j = start;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                let n: u32 = text[start..j]
                    .parse()
                    .map_err(|_| err(format!("malformed value `{}`", &text[i..j])))?;
                toks.push((
                    match kind {
                        Some('q') => Tok::Q(n),
                        Some('b') => Tok::B(n),
                        _ => return Err(err(format!("unknown value kind `{}`", &text[i..j]))),
                    },
                    line,
                ));
                i = j;
                continue;
            }
            if c == '@' || c.is_ascii_alphabetic() || c == '_' {
                let start = if c == '@' { i + 1 } else { i };
                let mut j = start;
                while j < bytes.len()
                    && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_' || bytes[j] == b'.')
                {
                    j += 1;
                }
                let word = text[start..j].to_string();
                toks.push((
                    if c == '@' {
                        Tok::Global(word)
                    } else {
                        Tok::Ident(word)
                    },
                    line,
                ));
                i = j;
                continue;
            }
            if c.is_ascii_digit() {
                let mut j = i;
                let mut float = false;
                while j < bytes.len() {
                    let d = bytes[j] as char;
                    if d.is_ascii_digit() {
                        j += 1;
                    } else if d == '.' || d == 'e' || d == 'E' {
                        float = true;
                        j += 1;
                    } else if (d == '-' || d == '+') && matches!(bytes[j - 1], b'e' | b'E') {
                        j += 1;
                    } else {
                        break;
                    }
                }
                let s = &text[i..j];
                toks.push((
                    if float {
                        Tok::Num(s.parse().map_err(|_| err(format!("bad number `{s}`")))?)
                    } else {
                        Tok::Int(s.parse().map_err(|_| err(format!("bad integer `{s}`")))?)
                    },
                    line,
                ));
                i = j;
                continue;
            }
            match SYMBOLS.iter().find(|s| text[i..].starts_with(**s)) {
                Some(s) => {
                    toks.push((Tok::Sym(s), line));
                    i += s.len();
                }
                None => return Err(err(format!("unexpected character `{c}`"))),
            }
        }
    }
    Ok(toks)
}

struct P {
    toks: Vec<(Tok, usize)>,
    pos: usize,
}

impl P {
    fn line(&self) -> usize {
        self.toks
            .get(self.pos.min(self.toks.len().saturating_sub(1)))
            .map_or(0, |t| t.1)
    }
    fn err<T>(&self, m: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError {
            line: self.line(),
            message: m.into(),
        })
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.0)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).map(|t| t.0.clone());
        self.pos += 1;
        t
    }
    fn eat(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(x)) if *x == s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<(), ParseError> {
        if self.eat(s) {
            Ok(())
        } else {
            self.err(format!("expected `{s}`, found {:?}", self.peek()))
        }
    }
    fn eat_ident(&mut self, w: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Ident(x)) if x == w) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn qval(&mut self) -> Result<QVal, ParseError> {
        match self.next() {
            Some(Tok::Q(n)) => Ok(QVal(n)),
            t => self.err(format!("expected quantum value, found {t:?}")),
        }
    }
    fn qlist(&mut self) -> Result<Vec<QVal>, ParseError> {
        let mut v = Vec::new();
        if !matches!(self.peek(), Some(Tok::Q(_))) {
            return Ok(v);
        }
        v.push(self.qval()?);
        while self.eat(",") {
            v.push(self.qval()?);
        }
        Ok(v)
    }

    fn func(&mut self) -> Result<Func, ParseError> {
        if !self.eat_ident("func") {
            return self.err("expected `func`");
        }
        let name = match self.next() {
            Some(Tok::Global(n)) => n,
            t => return self.err(format!("expected @name, found {t:?}")),
        };
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.eat(")") {
            params.push(self.qval()?);
            self.expect(":")?;
            if !self.eat_ident("qubit") {
                return self.err("parameters must be `qubit`");
            }
            self.eat(",");
        }
        self.expect("->")?;
        self.expect("(")?;
        let mut tys = Vec::new();
        while !self.eat(")") {
            match self.next() {
                Some(Tok::Ident(t)) if t == "qubit" || t == "bit" => tys.push(t),
                t => return self.err(format!("expected type, found {t:?}")),
            }
            self.eat(",");
        }
        self.expect("{")?;
        let body = self.body(&["return"])?;
        if !self.eat_ident("return") {
            return self.err("expected `return`");
        }
        let mut rets = Vec::new();
        loop {
            match self.peek() {
                Some(Tok::Q(n)) => {
                    rets.push(Ret::Q(QVal(*n)));
                    self.pos += 1;
                }
                Some(Tok::B(n)) => {
                    rets.push(Ret::B(BVal(*n)));
                    self.pos += 1;
                }
                _ => break,
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        let ret_tys: Vec<&str> = rets
            .iter()
            .map(|r| match r {
                Ret::Q(_) => "qubit",
                Ret::B(_) => "bit",
            })
            .collect();
        if ret_tys != tys.iter().map(String::as_str).collect::<Vec<_>>() {
            return self.err("return values do not match the declared result types");
        }
        if self.pos != self.toks.len() {
            return self.err("trailing input after function");
        }
        Ok(Func {
            name,
            params,
            body,
            rets,
        })
    }

    /// Parse instructions until one of the terminator identifiers or `}`.
    fn body(&mut self, stop: &[&str]) -> Result<Vec<Instr>, ParseError> {
        let mut out = Vec::new();
        loop {
            match self.peek() {
                None => return self.err("unexpected end of input"),
                Some(Tok::Ident(w)) if stop.contains(&w.as_str()) => return Ok(out),
                Some(Tok::Sym("}")) => return Ok(out),
                _ => out.push(self.instr()?),
            }
        }
    }

    fn instr(&mut self) -> Result<Instr, ParseError> {
        // Optional result list: values followed by `=`.
        let mut lhs_q = Vec::new();
        let mut lhs_b = None;
        let save = self.pos;
        loop {
            match self.peek() {
                Some(Tok::Q(n)) => {
                    lhs_q.push(QVal(*n));
                    self.pos += 1;
                }
                Some(Tok::B(n)) => {
                    lhs_b = Some(BVal(*n));
                    self.pos += 1;
                }
                _ => break,
            }
            if !self.eat(",") {
                break;
            }
        }
        if !self.eat("=") {
            self.pos = save;
            lhs_q.clear();
            lhs_b = None;
        }
        let op = match self.next() {
            Some(Tok::Ident(w)) => w,
            t => return self.err(format!("expected instruction, found {t:?}")),
        };
        let Some(op) = op.strip_prefix("q.") else {
            return self.err(format!("unknown instruction `{op}`"));
        };
        match op {
            "alloc" => {
                let n = match self.next() {
                    Some(Tok::Int(n)) => n,
                    t => return self.err(format!("expected count, found {t:?}")),
                };
                if usize::try_from(n).ok() != Some(lhs_q.len()) {
                    return self.err("q.alloc count does not match the number of results");
                }
                Ok(Instr::Alloc { results: lhs_q })
            }
            "measure_z" => {
                let arg = self.qval()?;
                match (lhs_b, lhs_q.as_slice()) {
                    (Some(bit), [result]) => Ok(Instr::MeasureZ {
                        arg,
                        bit,
                        result: *result,
                    }),
                    _ => self.err("q.measure_z produces `%b, %q`"),
                }
            }
            "reset" => {
                let arg = self.qval()?;
                match lhs_q.as_slice() {
                    [result] => Ok(Instr::Reset {
                        arg,
                        result: *result,
                    }),
                    _ => self.err("q.reset produces one quantum value"),
                }
            }
            "discard" => {
                let arg = self.qval()?;
                if !lhs_q.is_empty() || lhs_b.is_some() {
                    return self.err("q.discard produces no values");
                }
                Ok(Instr::Discard { arg })
            }
            "if" => {
                let cond = self.cexpr()?;
                self.expect("[")?;
                let args = self.qlist()?;
                self.expect("]")?;
                self.expect("{")?;
                let then_block = self.block()?;
                self.expect("}")?;
                if !self.eat_ident("else") {
                    return self.err("expected `else`");
                }
                self.expect("{")?;
                let else_block = self.block()?;
                self.expect("}")?;
                Ok(Instr::If {
                    cond,
                    args,
                    then_block,
                    else_block,
                    results: lhs_q,
                })
            }
            g => {
                let gate = GateKind::from_name(g).ok_or_else(|| ParseError {
                    line: self.line(),
                    message: format!("unknown gate `q.{g}`"),
                })?;
                let mut params = Vec::new();
                if self.eat("(") {
                    loop {
                        let neg = self.eat("-");
                        let v = match self.next() {
                            Some(Tok::Num(x)) => x,
                            Some(Tok::Int(x)) => x as f64,
                            t => return self.err(format!("expected parameter, found {t:?}")),
                        };
                        params.push(if neg { -v } else { v });
                        if !self.eat(",") {
                            break;
                        }
                    }
                    self.expect(")")?;
                }
                let args = self.qlist()?;
                Ok(Instr::Gate {
                    gate,
                    params,
                    args,
                    results: lhs_q,
                })
            }
        }
    }

    fn block(&mut self) -> Result<Block, ParseError> {
        self.expect("^")?;
        self.expect("(")?;
        let args = self.qlist()?;
        self.expect(")")?;
        self.expect(":")?;
        let body = self.body(&["yield"])?;
        if !self.eat_ident("yield") {
            return self.err("expected `yield`");
        }
        let yields = self.qlist()?;
        Ok(Block { args, body, yields })
    }

    // Classical expressions: standard precedence (manuscript §11).
    fn cexpr(&mut self) -> Result<CExpr, ParseError> {
        self.binary(0)
    }

    fn binary(&mut self, level: usize) -> Result<CExpr, ParseError> {
        const LEVELS: [&[(&str, BinOp)]; 5] = [
            &[("||", BinOp::Or)],
            &[("&&", BinOp::And)],
            &[
                ("==", BinOp::Eq),
                ("!=", BinOp::Ne),
                ("<=", BinOp::Le),
                (">=", BinOp::Ge),
                ("<", BinOp::Lt),
                (">", BinOp::Gt),
            ],
            &[("+", BinOp::Add), ("-", BinOp::Sub)],
            &[("*", BinOp::Mul), ("/", BinOp::Div)],
        ];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut lhs = self.binary(level + 1)?;
        'outer: loop {
            for (sym, op) in LEVELS[level] {
                if self.eat(sym) {
                    let rhs = self.binary(level + 1)?;
                    lhs = CExpr::Binary {
                        op: *op,
                        a: Box::new(lhs),
                        b: Box::new(rhs),
                    };
                    // Comparisons do not chain.
                    if level == 2 {
                        break 'outer;
                    }
                    continue 'outer;
                }
            }
            break;
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<CExpr, ParseError> {
        if self.eat("!") {
            return Ok(CExpr::Unary {
                op: UnOp::Not,
                e: Box::new(self.unary()?),
            });
        }
        if self.eat("-") {
            return Ok(CExpr::Unary {
                op: UnOp::Neg,
                e: Box::new(self.unary()?),
            });
        }
        match self.next() {
            Some(Tok::Int(v)) => Ok(CExpr::Int { v }),
            Some(Tok::B(b)) => Ok(CExpr::Bit { bit: b }),
            Some(Tok::Ident(w)) if w == "true" || w == "false" => {
                Ok(CExpr::Bool { v: w == "true" })
            }
            Some(Tok::Sym("(")) => {
                let e = self.cexpr()?;
                self.expect(")")?;
                Ok(e)
            }
            Some(Tok::Sym("[")) => {
                let mut bits = Vec::new();
                loop {
                    match self.next() {
                        Some(Tok::B(b)) => bits.push(b),
                        t => return self.err(format!("expected bit in register, found {t:?}")),
                    }
                    if !self.eat(",") {
                        break;
                    }
                }
                self.expect("]")?;
                Ok(CExpr::Reg { bits })
            }
            t => self.err(format!("expected expression, found {t:?}")),
        }
    }
}

/// Parse the textual SSA form produced by [`Func`]'s `Display` implementation.
pub fn parse(src: &str) -> Result<Func, ParseError> {
    let toks = lex(src)?;
    P { toks, pos: 0 }.func()
}

/// Map from SSA quantum values to their defining instruction index (debug aid).
pub fn definitions(f: &Func) -> HashMap<QVal, usize> {
    let mut m = HashMap::new();
    for p in &f.params {
        m.insert(*p, 0);
    }
    for (i, ins) in f.body.iter().enumerate() {
        match ins {
            Instr::Alloc { results } | Instr::Gate { results, .. } | Instr::If { results, .. } => {
                for r in results {
                    m.insert(*r, i);
                }
            }
            Instr::MeasureZ { result, .. } | Instr::Reset { result, .. } => {
                m.insert(*result, i);
            }
            Instr::Discard { .. } => {}
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuit::{Op, QubitInfo};

    fn q(name: &str) -> QubitInfo {
        QubitInfo {
            name: name.into(),
            port: None,
            input: false,
        }
    }

    fn bell() -> Circuit {
        let mut c = Circuit::new("Bell");
        c.qubits = vec![q("a"), q("b")];
        c.bits = vec!["result[0]".into(), "result[1]".into()];
        c.ops = vec![
            Op::gate(GateKind::H, vec![0]),
            Op::gate(GateKind::Cx, vec![0, 1]),
            Op::new(OpKind::Measure { qubit: 0, bit: 0 }),
            Op::new(OpKind::Measure { qubit: 1, bit: 1 }),
            Op::new(OpKind::Discard { qubit: 0 }),
            Op::new(OpKind::Discard { qubit: 1 }),
        ];
        c.output = Output::Bits(vec![0, 1]);
        c
    }

    #[test]
    fn bell_matches_manuscript_listing() {
        let f = lower(&bell()).unwrap();
        verify(&f).unwrap();
        let text = f.to_string();
        let expected = "\
func @Bell() -> (bit, bit) {
  %q0, %q1 = q.alloc 2
  %q2 = q.h %q0
  %q3, %q4 = q.cx %q2, %q1
  %b0, %q5 = q.measure_z %q3
  %b1, %q6 = q.measure_z %q4
  q.discard %q5
  q.discard %q6
  return %b0, %b1
}
";
        assert_eq!(text, expected);
        assert_eq!(parse(&text).unwrap(), f);
    }

    #[test]
    fn feedback_round_trips_and_verifies() {
        let mut c = Circuit::new("ResetByFeedback");
        c.qubits = vec![q("q")];
        c.bits = vec!["m".into(), "result".into()];
        c.ops = vec![
            Op::gate(GateKind::H, vec![0]),
            Op::new(OpKind::Measure { qubit: 0, bit: 0 }),
            Op::new(OpKind::If {
                cond: CExpr::Binary {
                    op: BinOp::Eq,
                    a: Box::new(CExpr::Bit { bit: 0 }),
                    b: Box::new(CExpr::Int { v: 1 }),
                },
                then_ops: vec![Op::gate(GateKind::X, vec![0])],
                else_ops: vec![],
            }),
            Op::gate_p(GateKind::Rz, vec![std::f64::consts::FRAC_PI_4], vec![0]),
            Op::new(OpKind::Measure { qubit: 0, bit: 1 }),
            Op::new(OpKind::Discard { qubit: 0 }),
        ];
        c.output = Output::Bits(vec![1]);
        let f = lower(&c).unwrap();
        verify(&f).unwrap();
        let text = f.to_string();
        assert!(text.contains("q.if (%b0 == 1) [%q2] {"), "{text}");
        assert_eq!(parse(&text).unwrap(), f);
    }

    #[test]
    fn verifier_rejects_duplication_leak_alias_and_undefined_bits() {
        let dup = "func @D() -> () {\n %q0, %q1 = q.alloc 2\n %q2, %q3 = q.cx %q0, %q1\n q.discard %q2\n q.discard %q2\n q.discard %q3\n return\n}";
        assert!(matches!(
            verify(&parse(dup).unwrap()).unwrap_err()[0],
            SsaError::Reused(_)
        ));

        let leak = "func @L() -> () {\n %q0 = q.alloc 1\n %q1 = q.h %q0\n return\n}";
        assert_eq!(
            verify(&parse(leak).unwrap()).unwrap_err(),
            vec![SsaError::Leaked(QVal(1))]
        );

        let alias = "func @A() -> () {\n %q0 = q.alloc 1\n %q1, %q2 = q.cx %q0, %q0\n q.discard %q1\n q.discard %q2\n return\n}";
        let errs = verify(&parse(alias).unwrap()).unwrap_err();
        assert!(errs.contains(&SsaError::Aliased(QVal(0))), "{errs:?}");

        let bit = "func @B() -> () {\n %q0 = q.alloc 1\n %q1 = q.if (%b7 == 1) [%q0] {\n ^(%q2):\n yield %q2\n } else {\n ^(%q3):\n yield %q3\n }\n q.discard %q1\n return\n}";
        assert_eq!(
            verify(&parse(bit).unwrap()).unwrap_err(),
            vec![SsaError::Undefined("%b7".into())]
        );
    }

    #[test]
    fn region_isolation_rejects_captured_qubits() {
        // %q0 is used inside the branch without being passed as a block argument.
        let src = "func @I() -> () {\n %q0, %q1 = q.alloc 2\n %b0, %q2 = q.measure_z %q1\n q.if (%b0 == 1) [] {\n ^():\n %q3 = q.x %q0\n q.discard %q3\n yield\n } else {\n ^():\n yield\n }\n q.discard %q0\n q.discard %q2\n return\n}";
        let errs = verify(&parse(src).unwrap()).unwrap_err();
        assert_eq!(errs, vec![SsaError::Captured(QVal(0))]);
    }

    #[test]
    fn lowering_detects_use_after_discard() {
        let mut c = Circuit::new("Bad");
        c.qubits = vec![q("q")];
        c.ops = vec![
            Op::new(OpKind::Discard { qubit: 0 }),
            Op::gate(GateKind::H, vec![0]),
        ];
        assert_eq!(lower(&c), Err(LowerError::UseAfterDiscard("q".into())));
    }
}
