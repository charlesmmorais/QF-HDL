//! Elaboration and checking.
//!
//! Elaboration turns a module (with concrete generic arguments) into a flat,
//! structured [`Circuit`]: `for` loops are unrolled, statically decidable `if`s
//! are folded, unitary and module calls are inlined (with `adjoint` derived by
//! reversing the order and taking each gate's adjoint, manuscript §5.4), and
//! classical control that depends on measurements stays as `If`.
//!
//! The same pass enforces the static semantics of manuscript §6.2: types,
//! effects, and **linear ownership** of qubits (E1001–E1006).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;

use qf_ir::{
    BinOp, CExpr, Circuit, Effect, EffectSet, GateKind, Op, OpKind, Output, QubitInfo, SrcSpan,
    UnOp,
};
use qf_syntax::ast::*;
use qf_syntax::diag::{Diagnostic, Suggestion, TextEdit};
use qf_syntax::span::Span;

use crate::value::{self, ConstError, Value};

// ─────────────────────────────────────────────────────────────────────────────
// Public results
// ─────────────────────────────────────────────────────────────────────────────

/// An elaborated module instance.
#[derive(Debug, Clone, PartialEq)]
pub struct Elaborated {
    pub circuit: Circuit,
    /// Exported port labels (`ctrl`, `data[2]`) → qubit index in the circuit.
    pub ports: BTreeMap<String, u32>,
    pub effects: EffectSet,
}

/// Per-source-position facts collected while checking (for the editor).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facts {
    /// Effects of each source statement (union over all elaborations).
    pub stmt_effects: BTreeMap<(u32, u32), EffectSet>,
    /// Hover text at a span.
    pub hovers: BTreeMap<(u32, u32), String>,
    /// Use-site span → definition span.
    pub definitions: BTreeMap<(u32, u32), Span>,
}

impl Facts {
    fn merge(&mut self, other: Facts) {
        for (k, v) in other.stmt_effects {
            let e = self.stmt_effects.entry(k).or_default();
            *e = e.union(v);
        }
        self.hovers.extend(other.hovers);
        self.definitions.extend(other.definitions);
    }
}

fn key(s: Span) -> (u32, u32) {
    (s.start, s.end)
}

fn src_span(s: Span) -> Option<SrcSpan> {
    Some(SrcSpan {
        start: s.start,
        end: s.end,
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// Bindings and state
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
enum Binding {
    Const {
        value: Value,
        def: Span,
    },
    Qubits {
        ids: Vec<u32>,
        array: bool,
        def: Span,
        /// Value of [`Elaborator::epoch`] when the binding was created. The
        /// binding is stale for a qubit revived after it (see `revived`).
        epoch: u64,
    },
    Bits {
        bits: Vec<u32>,
        array: bool,
        def: Span,
    },
    Runtime {
        expr: CExpr,
        def: Span,
    },
}

impl Binding {
    fn def(&self) -> Span {
        match self {
            Binding::Const { def, .. }
            | Binding::Qubits { def, .. }
            | Binding::Bits { def, .. }
            | Binding::Runtime { def, .. } => *def,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndKind {
    Discarded,
    Transferred,
    Returned,
}

impl EndKind {
    fn verb(self) -> &'static str {
        match self {
            EndKind::Discarded => "discarded",
            EndKind::Transferred => "transferred with `in`",
            EndKind::Returned => "returned",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QState {
    Alive,
    Ended(EndKind, Span),
}

/// A qubit that a scope must see released before it ends (E1005).
#[derive(Debug)]
struct Owned {
    id: u32,
    /// Where the scope acquired it: the declaration or the `let` binding.
    origin: Span,
    /// Source-level name (`q`, `q[1]`), used in the suggested `discard`.
    name: String,
    /// Acquired as the result of a module call rather than allocated.
    bound: bool,
}

/// One lexical scope: names and the qubits it owns.
#[derive(Debug, Default)]
struct Scope {
    names: HashMap<String, Binding>,
    owned: Vec<Owned>,
}

/// The value a module returns: bound by a caller, or the output of a
/// top-level module.
#[derive(Debug, Clone)]
enum CallResult {
    Qubits { ids: Vec<u32>, array: bool },
    Bits { bits: Vec<u32>, array: bool },
}

/// Result of evaluating an expression.
#[derive(Debug, Clone)]
enum Eval {
    Const(Value),
    Runtime(CExpr),
}

#[derive(Debug, Clone, Copy)]
enum Callable<'f> {
    Module(&'f ModuleDecl),
    Unitary(&'f UnitaryDecl),
}

/// Context of the body currently being elaborated.
#[derive(Debug, Clone, Copy)]
struct Frame<'f> {
    /// `Some` while elaborating a `unitary` body.
    unitary: Option<&'f UnitaryDecl>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Elaborator
// ─────────────────────────────────────────────────────────────────────────────

/// Index of callable declarations in a file.
pub(crate) struct Index<'f> {
    callables: HashMap<&'f str, Callable<'f>>,
}

impl<'f> Index<'f> {
    pub fn new(file: &'f File) -> Self {
        let mut callables = HashMap::new();
        for d in &file.decls {
            match d {
                Decl::Module(m) => {
                    callables
                        .entry(m.name.name.as_str())
                        .or_insert(Callable::Module(m));
                }
                Decl::Unitary(u) => {
                    callables
                        .entry(u.name.name.as_str())
                        .or_insert(Callable::Unitary(u));
                }
                _ => {}
            }
        }
        Index { callables }
    }
}

/// Most units of elaboration work for one entry module: statements elaborated,
/// loop iterations and operations emitted. Elaboration unrolls loops and
/// inlines calls, so without a bound a short source (nested loops with large
/// constant ranges) could exhaust time or memory in `qf check`, the language
/// server or the MCP server. The bound is far above every example and lesson.
pub const MAX_ELABORATION_WORK: u64 = 1 << 20;

pub(crate) struct Elaborator<'f> {
    index: &'f Index<'f>,
    scopes: Vec<Scope>,
    qstate: Vec<QState>,
    /// Per qubit: the epoch and the call at which it was last returned to a
    /// caller. A pass-through (`module Id(in qubit a) -> qubit { return a; }`)
    /// hands back the same qubit under a new name; bindings older than that
    /// must not reach it any more.
    revived: Vec<Option<(u64, Span)>>,
    /// Incremented each time a call returns qubits to its caller.
    epoch: u64,
    circuit: Circuit,
    ports: BTreeMap<String, u32>,
    port_spans: HashMap<String, Span>,
    call_stack: Vec<String>,
    prefixes: Vec<String>,
    diags: Vec<Diagnostic>,
    facts: Facts,
    bit_names: HashMap<String, usize>,
    /// Work spent so far, against [`MAX_ELABORATION_WORK`].
    work: u64,
    /// Set once the budget is exceeded; elaboration then stops (E1020).
    exhausted: bool,
}

impl<'f> Elaborator<'f> {
    pub fn new(index: &'f Index<'f>, name: &str) -> Self {
        Elaborator {
            index,
            scopes: vec![Scope::default()],
            qstate: Vec::new(),
            revived: Vec::new(),
            epoch: 0,
            circuit: Circuit::new(name),
            ports: BTreeMap::new(),
            port_spans: HashMap::new(),
            call_stack: Vec::new(),
            prefixes: vec![String::new()],
            diags: Vec::new(),
            facts: Facts::default(),
            bit_names: HashMap::new(),
            work: 0,
            exhausted: false,
        }
    }

    /// Spend `units` of elaboration work at `span`. Returns false, after
    /// reporting E1020 once, when the budget is exhausted.
    fn charge(&mut self, units: u64, span: Span) -> bool {
        if self.exhausted {
            return false;
        }
        self.work = self.work.saturating_add(units);
        if self.work > MAX_ELABORATION_WORK {
            self.exhausted = true;
            self.err(
                Diagnostic::error(
                    "E1020",
                    format!(
                        "elaboration exceeds its limit of {MAX_ELABORATION_WORK} steps (statements, loop iterations and operations, after unrolling loops and inlining calls)"
                    ),
                )
                .with_primary(span, "the limit is reached here"),
            );
        }
        !self.exhausted
    }

    pub fn into_parts(self) -> (Circuit, BTreeMap<String, u32>, Vec<Diagnostic>, Facts) {
        (self.circuit, self.ports, self.diags, self.facts)
    }

    fn err(&mut self, d: Diagnostic) {
        self.diags.push(d);
    }

    // ── scopes ──────────────────────────────────────────────────────────────

    fn lookup(&self, name: &str) -> Option<&Binding> {
        self.scopes.iter().rev().find_map(|s| s.names.get(name))
    }

    fn declare(&mut self, name: &Ident, b: Binding, hover: String) {
        let scope = self.scopes.last_mut().expect("scope stack is never empty");
        if let Some(prev) = scope.names.get(&name.name) {
            let prev_def = prev.def();
            self.diags.push(
                Diagnostic::error(
                    "E1013",
                    format!("`{}` is already declared in this scope", name.name),
                )
                .with_primary(name.span, "redeclared here")
                .with_secondary(prev_def, "first declared here")
                .with_rule("§11 names"),
            );
            return;
        }
        scope.names.insert(name.name.clone(), b);
        self.facts.hovers.insert(key(name.span), hover);
    }

    fn resolve(&mut self, name: &Ident) -> Option<Binding> {
        match self.lookup(&name.name).cloned() {
            Some(b) => {
                let def = b.def();
                self.facts.definitions.insert(key(name.span), def);
                if let Some(h) = self.facts.hovers.get(&key(def)).cloned() {
                    self.facts.hovers.insert(key(name.span), h);
                }
                Some(b)
            }
            None => {
                let mut d = Diagnostic::error(
                    "E1009",
                    format!("cannot find `{}` in this scope", name.name),
                )
                .with_primary(name.span, "not declared")
                .with_rule("§11 names");
                if let Some(similar) = self.similar_name(&name.name) {
                    d = d.with_suggestion(Suggestion {
                        message: format!("a binding with a similar name exists: `{similar}`"),
                        edits: vec![TextEdit {
                            span: name.span,
                            text: similar,
                        }],
                        verified: false,
                    });
                }
                self.err(d);
                None
            }
        }
    }

    fn similar_name(&self, name: &str) -> Option<String> {
        self.scopes
            .iter()
            .flat_map(|s| s.names.keys())
            .filter(|k| edit_distance(k, name) <= 2.min(name.len().saturating_sub(1)).max(1))
            .min_by_key(|k| edit_distance(k, name))
            .cloned()
    }

    fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    /// Pop a scope, reporting qubits it owns that are still alive (E1005).
    fn pop_scope(&mut self, end: Span) {
        let scope = self.scopes.pop().expect("scope stack is never empty");
        for owned in scope.owned {
            let id = owned.id;
            if self.qstate[id as usize] == QState::Alive {
                let (subject, origin, note) = if owned.bound {
                    (
                        owned.name.clone(),
                        "bound here to the result of a call",
                        "a qubit returned by a call belongs to the caller and must be closed with `discard` (or transferred with `return`)",
                    )
                } else {
                    (
                        self.circuit.qubits[id as usize].name.clone(),
                        "allocated here",
                        "ancillas must be closed explicitly with `discard` (or transferred with `return`)",
                    )
                };
                let name = owned.name;
                let insert_at = end.start as usize;
                self.err(
                    Diagnostic::error("E1005", format!("qubit `{subject}` is never released"))
                        .with_primary(owned.origin, origin)
                        .with_secondary(
                            Span::new(insert_at, insert_at + 1),
                            "scope ends while it is still alive",
                        )
                        .with_note(note)
                        .with_rule("§6.2 linear ownership; §11")
                        .with_suggestion(Suggestion {
                            message: format!("add `discard {name};` before the end of the scope"),
                            edits: vec![TextEdit {
                                span: Span::new(insert_at, insert_at),
                                text: format!("discard {name};\n"),
                            }],
                            verified: false,
                        }),
                );
                // Avoid cascades.
                self.qstate[id as usize] = QState::Ended(EndKind::Discarded, end);
            }
        }
    }

    fn alloc(&mut self, name: String, port: Option<String>, input: bool, decl: Span) -> u32 {
        let id = self.circuit.qubits.len() as u32;
        let prefix = self.prefixes.last().cloned().unwrap_or_default();
        self.circuit.qubits.push(QubitInfo {
            name: format!("{prefix}{name}"),
            port,
            input,
        });
        self.qstate.push(QState::Alive);
        self.revived.push(None);
        if !input {
            self.scopes
                .last_mut()
                .expect("scope stack is never empty")
                .owned
                .push(Owned {
                    id,
                    origin: decl,
                    name,
                    bound: false,
                });
        }
        id
    }

    fn new_bit(&mut self, name: String) -> u32 {
        let n = self.bit_names.entry(name.clone()).or_insert(0);
        *n += 1;
        let full = if *n == 1 { name } else { format!("{name}#{n}") };
        self.circuit.bits.push(full);
        (self.circuit.bits.len() - 1) as u32
    }

    // ── expressions ─────────────────────────────────────────────────────────

    fn eval(&mut self, e: &Expr) -> Option<Eval> {
        match &e.kind {
            ExprKind::Int { text } => match text.parse::<i64>() {
                Ok(v) => Some(Eval::Const(Value::Int(v))),
                Err(_) => {
                    self.err(
                        Diagnostic::error("E0003", "integer literal out of range")
                            .with_primary(e.span, "too large"),
                    );
                    None
                }
            },
            ExprKind::Decimal { text } => text
                .parse::<f64>()
                .ok()
                .map(|v| Eval::Const(Value::Real(v))),
            ExprKind::Time(t) => match t.picoseconds() {
                Some(ps) => Some(Eval::Const(Value::Time(ps))),
                None => {
                    self.err(
                        Diagnostic::error(
                            "E0003",
                            "time literal is not an integer number of picoseconds",
                        )
                        .with_primary(e.span, "durations are normalized to integer picoseconds")
                        .with_rule("§7.3 unit normalization (rev. 4)"),
                    );
                    None
                }
            },
            ExprKind::Pi => Some(Eval::Const(Value::Real(PI))),
            ExprKind::Bool { value } => Some(Eval::Const(Value::Bool(*value))),
            ExprKind::Paren { inner } => self.eval(inner),
            ExprKind::Name { name, index } => self.eval_name(name, index.as_deref(), e.span),
            ExprKind::Unary { op, operand } => {
                let v = self.eval(operand)?;
                match (op, v) {
                    (UnaryOp::Neg, Eval::Const(Value::Int(i))) => Some(Eval::Const(Value::Int(-i))),
                    (UnaryOp::Neg, Eval::Const(Value::Real(r))) => {
                        Some(Eval::Const(Value::Real(-r)))
                    }
                    (UnaryOp::Not, Eval::Const(Value::Bool(b))) => {
                        Some(Eval::Const(Value::Bool(!b)))
                    }
                    (op, Eval::Runtime(x)) => Some(Eval::Runtime(CExpr::Unary {
                        op: match op {
                            UnaryOp::Neg => UnOp::Neg,
                            UnaryOp::Not => UnOp::Not,
                        },
                        e: Box::new(x),
                    })),
                    (op, Eval::Const(v)) => {
                        let sym = if *op == UnaryOp::Neg { "-" } else { "!" };
                        self.err(
                            Diagnostic::error(
                                "E1014",
                                format!("`{sym}` is not defined for {}", v.type_name()),
                            )
                            .with_primary(e.span, "type mismatch"),
                        );
                        None
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let a = self.eval(lhs)?;
                let b = self.eval(rhs)?;
                match (a, b) {
                    (Eval::Const(x), Eval::Const(y)) => match value::binary(*op, x, y) {
                        Ok(v) => Some(Eval::Const(v)),
                        Err(ConstError::Type(m)) => {
                            self.err(
                                Diagnostic::error("E1014", m).with_primary(e.span, "type mismatch"),
                            );
                            None
                        }
                        Err(ConstError::Overflow) => {
                            self.err(
                                Diagnostic::error(
                                    "E1010",
                                    "arithmetic overflow in constant expression",
                                )
                                .with_primary(e.span, "overflows"),
                            );
                            None
                        }
                        Err(ConstError::DivisionByZero) => {
                            self.err(
                                Diagnostic::error(
                                    "E1010",
                                    "division by zero in constant expression",
                                )
                                .with_primary(e.span, "divides by zero"),
                            );
                            None
                        }
                    },
                    (a, b) => {
                        let a = self.runtime_operand(a, lhs.span)?;
                        let b = self.runtime_operand(b, rhs.span)?;
                        Some(Eval::Runtime(CExpr::Binary {
                            op: map_binop(*op),
                            a: Box::new(a),
                            b: Box::new(b),
                        }))
                    }
                }
            }
        }
    }

    fn runtime_operand(&mut self, v: Eval, span: Span) -> Option<CExpr> {
        match v {
            Eval::Runtime(x) => Some(x),
            Eval::Const(Value::Int(v)) => Some(CExpr::Int { v }),
            Eval::Const(Value::Bool(v)) => Some(CExpr::Bool { v }),
            Eval::Const(v) => {
                self.err(
                    Diagnostic::error(
                        "E1014",
                        format!(
                            "a {} cannot be combined with measurement results",
                            v.type_name()
                        ),
                    )
                    .with_primary(span, "only integers and booleans exist at run time")
                    .with_rule("§11 classical expressions"),
                );
                None
            }
        }
    }

    fn eval_name(&mut self, name: &Ident, index: Option<&Expr>, span: Span) -> Option<Eval> {
        let b = self.resolve(name)?;
        match b {
            Binding::Const { value, .. } => {
                if index.is_some() {
                    self.err(
                        Diagnostic::error(
                            "E1014",
                            format!("`{}` is a scalar and cannot be indexed", name.name),
                        )
                        .with_primary(span, "not an array"),
                    );
                    return None;
                }
                Some(Eval::Const(value))
            }
            Binding::Runtime { expr, .. } => Some(Eval::Runtime(expr)),
            Binding::Bits { bits, array, .. } => match (index, array) {
                (None, false) => Some(Eval::Runtime(CExpr::Bit { bit: bits[0] })),
                (None, true) => Some(Eval::Runtime(CExpr::Reg { bits })),
                (Some(ix), true) => {
                    let i = self.const_index(ix, bits.len(), &name.name)?;
                    Some(Eval::Runtime(CExpr::Bit { bit: bits[i] }))
                }
                (Some(_), false) => {
                    self.err(
                        Diagnostic::error(
                            "E1014",
                            format!("`{}` is a single bit and cannot be indexed", name.name),
                        )
                        .with_primary(span, "not a register"),
                    );
                    None
                }
            },
            Binding::Qubits { .. } => {
                self.err(
                    Diagnostic::error(
                        "E1014",
                        format!("qubit `{}` used as a classical value", name.name),
                    )
                    .with_primary(span, "qubits have no classical value")
                    .with_note("measure it first: `let m = measure q;`")
                    .with_rule("§6.2 types"),
                );
                None
            }
        }
    }

    /// Evaluate a constant expression.
    fn const_value(&mut self, e: &Expr, what: &str) -> Option<Value> {
        match self.eval(e)? {
            Eval::Const(v) => Some(v),
            Eval::Runtime(_) => {
                self.err(
                    Diagnostic::error("E1010", format!("{what} must be a compile-time constant"))
                        .with_primary(e.span, "depends on a measurement result")
                        .with_rule("§11: elaborated statically"),
                );
                None
            }
        }
    }

    fn const_uint(&mut self, e: &Expr, what: &str) -> Option<u64> {
        match self.const_value(e, what)? {
            Value::Int(i) if i >= 0 => Some(i as u64),
            v => {
                self.err(
                    Diagnostic::error(
                        "E1014",
                        format!("{what} must be a non-negative integer, found {v}"),
                    )
                    .with_primary(e.span, "expected uint"),
                );
                None
            }
        }
    }

    fn const_index(&mut self, e: &Expr, len: usize, name: &str) -> Option<usize> {
        let i = self.const_uint(e, "an index")?;
        if (i as usize) < len {
            Some(i as usize)
        } else {
            self.err(
                Diagnostic::error(
                    "E1008",
                    format!("index {i} is out of bounds for `{name}` of size {len}"),
                )
                .with_primary(
                    e.span,
                    qf_syntax::diag::valid_range("index", "indices", len as u64),
                )
                .with_rule("§11 static indices"),
            );
            None
        }
    }

    // ── operands ────────────────────────────────────────────────────────────

    /// Resolve a quantum operand to qubit ids (arrays expand, lists flatten).
    fn qubits(&mut self, op: &Operand) -> Option<Vec<(u32, Span)>> {
        match op {
            Operand::List { items, .. } => {
                let mut out = Vec::new();
                for it in items {
                    out.extend(self.qubits(it)?);
                }
                Some(out)
            }
            Operand::Name { name, index, span } => match self.resolve(name)? {
                Binding::Qubits {
                    ids, array, epoch, ..
                } => match (index, array) {
                    (None, _) => {
                        self.check_current(name, &ids, epoch, *span)?;
                        Some(ids.iter().map(|q| (*q, *span)).collect())
                    }
                    (Some(ix), true) => {
                        let i = self.const_index(ix, ids.len(), &name.name)?;
                        self.check_current(name, &ids[i..=i], epoch, *span)?;
                        Some(vec![(ids[i], *span)])
                    }
                    (Some(_), false) => {
                        self.err(
                            Diagnostic::error(
                                "E1014",
                                format!("`{}` is a single qubit and cannot be indexed", name.name),
                            )
                            .with_primary(*span, "not an array"),
                        );
                        None
                    }
                },
                other => {
                    let kind = match other {
                        Binding::Bits { .. } => "a classical bit",
                        _ => "a classical value",
                    };
                    self.err(
                        Diagnostic::error(
                            "E1014",
                            format!("`{}` is {kind}, expected a qubit", name.name),
                        )
                        .with_primary(*span, "not a qubit")
                        .with_rule("§6.2 types"),
                    );
                    None
                }
            },
        }
    }

    /// Reject a binding that a later call result superseded (E1001): after
    /// `let r = Id(q);` passes `q` through, only `r` names that qubit.
    fn check_current(&mut self, name: &Ident, ids: &[u32], epoch: u64, span: Span) -> Option<()> {
        let Some((_, at)) = ids
            .iter()
            .filter_map(|q| self.revived[*q as usize])
            .find(|(revived, _)| *revived > epoch)
        else {
            return Some(());
        };
        self.err(
            Diagnostic::error(
                "E1001",
                format!(
                    "use of `{}` after it was {}",
                    name.name,
                    EndKind::Transferred.verb()
                ),
            )
            .with_primary(span, "used here")
            .with_secondary(at, "transferred here; the call's result now owns the qubit")
            .with_note(
                "qubit references are linear: use the name bound to the call's result instead",
            )
            .with_rule("§6.2 linear ownership"),
        );
        None
    }

    /// Whether an operand denotes a single qubit (scalar or indexed element).
    fn is_scalar(&self, op: &Operand) -> bool {
        match op {
            Operand::List { .. } => false,
            Operand::Name { name, index, .. } => {
                index.is_some()
                    || matches!(
                        self.lookup(&name.name),
                        Some(Binding::Qubits { array: false, .. })
                    )
            }
        }
    }

    /// Check that every qubit is alive (E1001) and pairwise distinct (E1002).
    fn use_qubits(&mut self, qs: &[(u32, Span)], what: &str) -> bool {
        let mut ok = true;
        let mut seen: HashMap<u32, Span> = HashMap::new();
        for (q, sp) in qs {
            if let Some(first) = seen.insert(*q, *sp) {
                let name = self.circuit.qubits[*q as usize].name.clone();
                self.err(
                    Diagnostic::error("E1002", format!("qubit `{name}` is used twice in one {what}"))
                        .with_primary(*sp, "second use")
                        .with_secondary(first, "first use")
                        .with_note("operands of one operation must be distinct, e.g. control and target of `cx`")
                        .with_rule("§6.2 aliasing"),
                );
                ok = false;
            }
            if let QState::Ended(kind, at) = self.qstate[*q as usize] {
                let name = self.circuit.qubits[*q as usize].name.clone();
                self.err(
                    Diagnostic::error("E1001", format!("use of qubit `{name}` after it was {}", kind.verb()))
                        .with_primary(*sp, "used here")
                        .with_secondary(at, format!("{} here", kind.verb()))
                        .with_note("qubit references are linear: after discard, transfer or return the capability no longer exists")
                        .with_rule("§6.2 linear ownership"),
                );
                ok = false;
            }
        }
        ok
    }

    // ── statements ──────────────────────────────────────────────────────────

    fn forbid_in_unitary(
        &mut self,
        frame: Frame<'f>,
        effect: Effect,
        span: Span,
        what: &str,
    ) -> bool {
        if let Some(u) = frame.unitary {
            self.err(
                Diagnostic::error(
                    "E1019",
                    format!("{what} is not allowed in `unitary {}`", u.name.name),
                )
                .with_primary(
                    span,
                    format!("effect {} ({})", effect.letter(), effect.api_name()),
                )
                .with_secondary(u.name.span, "declared `unitary` here")
                .with_note("a `unitary` block admits only effect U")
                .with_rule("§6.2 effects"),
            );
            return true;
        }
        false
    }

    fn block_stmts(&mut self, stmts: &[Stmt], frame: Frame<'f>, out: &mut Vec<Op>) {
        for s in stmts {
            self.stmt(s, frame, out);
        }
    }

    fn record_effects(&mut self, span: Span, ops: &[Op], extra: EffectSet) {
        let mut e = extra;
        for o in ops {
            e = e.union(o.kind.effects());
        }
        let slot = self.facts.stmt_effects.entry(key(span)).or_default();
        *slot = slot.union(e);
    }

    fn stmt(&mut self, s: &Stmt, frame: Frame<'f>, out: &mut Vec<Op>) {
        if !self.charge(1, s.span) {
            return;
        }
        let mut ops = Vec::new();
        let mut extra = EffectSet::EMPTY;
        match &s.kind {
            StmtKind::Qubit { vars } => {
                if self.forbid_in_unitary(frame, Effect::Allocate, s.span, "allocation") {
                    return;
                }
                extra.insert(Effect::Allocate);
                for v in vars {
                    self.qubit_decl(v);
                }
            }
            StmtKind::Let { name, value } => match value {
                LetValue::Measure(operand) => {
                    if self.forbid_in_unitary(frame, Effect::Measure, s.span, "measurement") {
                        return;
                    }
                    let Some(qs) = self.qubits(operand) else {
                        return;
                    };
                    if !self.use_qubits(&qs, "measurement") {
                        return;
                    }
                    let scalar = self.is_scalar(operand);
                    let mut bits = Vec::with_capacity(qs.len());
                    for (i, (q, _)) in qs.iter().enumerate() {
                        let bname = if scalar {
                            name.name.clone()
                        } else {
                            format!("{}[{i}]", name.name)
                        };
                        let bit = self.new_bit(bname);
                        bits.push(bit);
                        ops.push(
                            Op::new(OpKind::Measure { qubit: *q, bit }).with_span(src_span(s.span)),
                        );
                    }
                    let ty = if scalar {
                        "bit".to_owned()
                    } else {
                        format!("bit[{}]", bits.len())
                    };
                    self.declare(
                        name,
                        Binding::Bits {
                            bits,
                            array: !scalar,
                            def: name.span,
                        },
                        format!("```qfhdl\nlet {}: {ty} = measure …\n```\nMeasurement result (Z basis). The measured qubits stay alive, conditioned on the outcome.", name.name),
                    );
                }
                LetValue::Call(c) => {
                    if let Some(result) = self.call(c, s.span, frame, Some(name), &mut ops) {
                        self.bind_result(name, c, result);
                    }
                }
                LetValue::Expr(e) => {
                    let Some(v) = self.eval(e) else { return };
                    let (b, desc) = match v {
                        Eval::Const(value) => (
                            Binding::Const {
                                value,
                                def: name.span,
                            },
                            format!(
                                "```qfhdl\nlet {}: {} = {value}\n```\nImmutable classical binding (constant).",
                                name.name,
                                value.type_name()
                            ),
                        ),
                        Eval::Runtime(expr) => (
                            Binding::Runtime {
                                expr,
                                def: name.span,
                            },
                            format!(
                                "```qfhdl\nlet {}\n```\nClassical value computed at run time from measurement results.",
                                name.name
                            ),
                        ),
                    };
                    self.declare(name, b, desc);
                }
            },
            StmtKind::Gate {
                gate,
                params,
                operands,
            } => self.gate(gate, params, operands, s.span, frame, &mut ops),
            StmtKind::Call(c) => {
                if let Some(result) = self.call(c, s.span, frame, None, &mut ops) {
                    self.drop_result(c, result, s.span);
                }
            }
            StmtKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let Some(c) = self.eval(cond) else { return };
                match c {
                    Eval::Const(Value::Bool(true)) => {
                        self.scoped_block(then_block, frame, &mut ops)
                    }
                    Eval::Const(Value::Bool(false)) => {
                        if let Some(b) = else_block {
                            self.scoped_block(b, frame, &mut ops);
                        }
                    }
                    Eval::Const(v) => {
                        self.err(
                            Diagnostic::error(
                                "E1014",
                                format!("condition must be a bool, found {}", v.type_name()),
                            )
                            .with_primary(cond.span, "expected bool"),
                        );
                    }
                    Eval::Runtime(expr) => {
                        if self.forbid_in_unitary(
                            frame,
                            Effect::ClassicalControlOrWait,
                            s.span,
                            "classical control on measurement results",
                        ) {
                            return;
                        }
                        // Both branches start from the same linear state. Qubits
                        // allocated inside a branch are local to it (its scope
                        // checks them), so only the shared prefix is restored
                        // and joined.
                        let before = self.qstate.clone();
                        let revived_before = self.revived.clone();
                        let mut then_ops = Vec::new();
                        self.scoped_block(then_block, frame, &mut then_ops);
                        let after_then = self.qstate[..before.len()].to_vec();
                        let revived_then = self.revived[..before.len()].to_vec();
                        self.qstate[..before.len()].copy_from_slice(&before);
                        self.revived[..before.len()].copy_from_slice(&revived_before);
                        let mut else_ops = Vec::new();
                        if let Some(b) = else_block {
                            self.scoped_block(b, frame, &mut else_ops);
                        }
                        self.join_branches(&after_then, s.span);
                        // A name superseded in either branch stays superseded.
                        for (now, then) in self.revived.iter_mut().zip(revived_then) {
                            if then.map(|(e, _)| e) > now.map(|(e, _)| e) {
                                *now = then;
                            }
                        }
                        ops.push(
                            Op::new(OpKind::If {
                                cond: expr,
                                then_ops,
                                else_ops,
                            })
                            .with_span(src_span(s.span)),
                        );
                    }
                }
            }
            StmtKind::For {
                var,
                start,
                end,
                body,
            } => {
                let (Some(a), Some(b)) = (
                    self.const_value(start, "a loop bound"),
                    self.const_value(end, "a loop bound"),
                ) else {
                    return;
                };
                let (Some(a), Some(b)) = (a.as_int(), b.as_int()) else {
                    self.err(
                        Diagnostic::error("E1014", "loop bounds must be integers")
                            .with_primary(start.span.to(end.span), "expected integers"),
                    );
                    return;
                };
                for i in a..b.max(a) {
                    if !self.charge(1, s.span) {
                        break;
                    }
                    self.push_scope();
                    self.declare(
                        var,
                        Binding::Const {
                            value: Value::Int(i),
                            def: var.span,
                        },
                        format!("```qfhdl\nfor {} in {a}..{b}\n```\nLoop variable, elaborated statically (half-open range).", var.name),
                    );
                    self.block_stmts(&body.stmts, frame, &mut ops);
                    self.pop_scope(body.span.to(Span::new(
                        body.span.end as usize - 1,
                        body.span.end as usize,
                    )));
                }
            }
            StmtKind::Parallel { body } => {
                let mut groups: Vec<(Span, HashSet<u32>)> = Vec::new();
                self.push_scope();
                for st in &body.stmts {
                    let mut sub = Vec::new();
                    self.stmt(st, frame, &mut sub);
                    let mut touched = HashSet::new();
                    collect_qubits(&sub, &mut touched);
                    for (prev_span, prev) in &groups {
                        if let Some(q) = touched.intersection(prev).next() {
                            let name = self.circuit.qubits[*q as usize].name.clone();
                            self.err(
                                Diagnostic::error(
                                    "E1006",
                                    format!("`parallel` statements overlap on qubit `{name}`"),
                                )
                                .with_primary(st.span, "uses it here")
                                .with_secondary(*prev_span, "and here")
                                .with_rule("§5.5 parallel requires distinct resources"),
                            );
                        }
                    }
                    groups.push((st.span, touched));
                    ops.extend(sub);
                }
                self.pop_scope(closing(body.span));
            }
            StmtKind::Return { value } => {
                self.err(
                    Diagnostic::error(
                        "E1011",
                        "`return` must be the last statement of a module body",
                    )
                    .with_primary(value.span().to(s.span), "not allowed here")
                    .with_rule("§11 return"),
                );
            }
            StmtKind::Discard { target } => {
                if self.forbid_in_unitary(frame, Effect::DiscardOrReset, s.span, "discard") {
                    return;
                }
                let Some(qs) = self.qubits(target) else {
                    return;
                };
                if self.use_qubits(&qs, "discard") {
                    for (q, _) in qs {
                        self.qstate[q as usize] = QState::Ended(EndKind::Discarded, s.span);
                        ops.push(Op::new(OpKind::Discard { qubit: q }).with_span(src_span(s.span)));
                    }
                }
            }
        }
        // Operations of nested statements were charged where they arose.
        let compound = matches!(
            s.kind,
            StmtKind::If { .. }
                | StmtKind::For { .. }
                | StmtKind::Parallel { .. }
                | StmtKind::Call(_)
                | StmtKind::Let {
                    value: LetValue::Call(_),
                    ..
                }
        );
        if !compound {
            self.charge(ops.len() as u64, s.span);
        }
        self.record_effects(s.span, &ops, extra);
        out.extend(ops);
    }

    fn scoped_block(&mut self, b: &Block, frame: Frame<'f>, out: &mut Vec<Op>) {
        self.push_scope();
        self.block_stmts(&b.stmts, frame, out);
        self.pop_scope(closing(b.span));
    }

    /// Merge linear states after a two-way branch (E1004 on mismatch).
    /// `after_then` covers the qubits that existed before the branch.
    fn join_branches(&mut self, after_then: &[QState], span: Span) {
        for (q, &a) in after_then.iter().enumerate() {
            let b = self.qstate[q];
            match (a, b) {
                (QState::Alive, QState::Ended(_, at)) | (QState::Ended(_, at), QState::Alive) => {
                    let name = self.circuit.qubits[q].name.clone();
                    self.err(
                        Diagnostic::error(
                            "E1004",
                            format!("branches leave qubit `{name}` in different states"),
                        )
                        .with_primary(span, "the branches of this `if` disagree")
                        .with_secondary(at, "its capability ends here in only one branch")
                        .with_note("both branches must end the qubit, or neither")
                        .with_rule("§6.2 mutually exclusive branches return compatible resources"),
                    );
                    self.qstate[q] = QState::Ended(EndKind::Discarded, at);
                }
                (QState::Ended(..), QState::Ended(..)) | (QState::Alive, QState::Alive) => {}
            }
        }
    }

    fn qubit_decl(&mut self, v: &VarDecl) {
        let size = match &v.size {
            None => None,
            Some(e) => match self.const_uint(e, "an array size") {
                Some(0) => {
                    self.err(
                        Diagnostic::error("E1014", "qubit arrays must have at least one element")
                            .with_primary(e.span, "size is 0"),
                    );
                    return;
                }
                Some(n) if n > 4096 => {
                    self.err(
                        Diagnostic::error(
                            "E1010",
                            format!("array size {n} exceeds the elaboration limit of 4096"),
                        )
                        .with_primary(e.span, "too large"),
                    );
                    return;
                }
                Some(n) => Some(n as usize),
                None => return,
            },
        };
        let label = v.port.as_ref().map(|p| p.name.clone());
        if let Some(p) = &v.port {
            if let Some(prev) = self.port_spans.get(&p.name).copied() {
                self.err(
                    Diagnostic::error(
                        "E1017",
                        format!("port label `{}` is exported twice", p.name),
                    )
                    .with_primary(p.span, "duplicate label")
                    .with_secondary(prev, "first exported here")
                    .with_rule("§7.2 labels are unique per module"),
                );
            } else if self.call_stack.is_empty() {
                self.port_spans.insert(p.name.clone(), p.span);
            }
        }
        let top = self.call_stack.is_empty();
        let ids: Vec<u32> = match size {
            None => {
                let id = self.alloc(v.name.name.clone(), label.clone(), false, v.span);
                if let (Some(l), true) = (&label, top) {
                    self.ports.insert(l.clone(), id);
                }
                vec![id]
            }
            Some(n) => (0..n)
                .map(|i| {
                    let port = label.as_ref().map(|l| format!("{l}[{i}]"));
                    let id =
                        self.alloc(format!("{}[{i}]", v.name.name), port.clone(), false, v.span);
                    if let (Some(p), true) = (port, top) {
                        self.ports.insert(p, id);
                    }
                    id
                })
                .collect(),
        };
        let ty = match size {
            None => "qubit".to_owned(),
            Some(n) => format!("qubit[{n}]"),
        };
        let port_desc = label.map_or(String::new(), |l| {
            format!(" — exported as port `{l}` for `place`")
        });
        self.declare(
            &v.name,
            Binding::Qubits {
                ids,
                array: size.is_some(),
                def: v.name.span,
                epoch: self.epoch,
            },
            format!("```qfhdl\nqubit {}: {ty}\n```\nLinear qubit reference, allocated in |0⟩{port_desc}.", v.name.name),
        );
    }

    fn gate(
        &mut self,
        gate: &Ident,
        params: &[Expr],
        operands: &[Operand],
        span: Span,
        frame: Frame<'f>,
        ops: &mut Vec<Op>,
    ) {
        let is_reset = gate.name == "reset";
        let kind = if is_reset {
            None
        } else {
            match GateKind::from_name(&gate.name) {
                Some(k) => Some(k),
                None => {
                    self.err(
                        Diagnostic::error("E1009", format!("unknown gate `{}`", gate.name))
                            .with_primary(gate.span, "not a core gate"),
                    );
                    return;
                }
            }
        };
        if is_reset && self.forbid_in_unitary(frame, Effect::DiscardOrReset, span, "reset") {
            return;
        }
        let (arity, nparams) = kind.map_or((1, 0), |k| (k.arity(), k.num_params()));
        if params.len() != nparams {
            self.err(
                Diagnostic::error(
                    "E1015",
                    format!(
                        "`{}` takes {nparams} parameter(s), found {}",
                        gate.name,
                        params.len()
                    ),
                )
                .with_primary(gate.span.to(span), "wrong number of parameters")
                .with_rule("§11 arity is semantic"),
            );
            return;
        }
        if operands.len() != arity {
            self.err(
                Diagnostic::error(
                    "E1015",
                    format!(
                        "`{}` takes {arity} qubit operand(s), found {}",
                        gate.name,
                        operands.len()
                    ),
                )
                .with_primary(span, "wrong number of operands")
                .with_rule("§11 arity is semantic"),
            );
            return;
        }
        let mut pvals = Vec::with_capacity(params.len());
        for p in params {
            match self.const_value(p, "a gate parameter") {
                Some(v) => match v.as_f64() {
                    Some(x) if x.is_finite() => pvals.push(x),
                    _ => {
                        self.err(
                            Diagnostic::error(
                                "E1014",
                                format!(
                                    "gate parameter must be a finite real number, found {}",
                                    v.type_name()
                                ),
                            )
                            .with_primary(p.span, "expected an angle"),
                        );
                        return;
                    }
                },
                None => return,
            }
        }
        let mut lists = Vec::with_capacity(operands.len());
        for o in operands {
            let Some(qs) = self.qubits(o) else { return };
            lists.push(qs);
        }
        // Broadcasting: every operand is a scalar or an array of common length.
        let width = lists.iter().map(Vec::len).max().unwrap_or(1);
        if lists.iter().any(|l| l.len() != 1 && l.len() != width) {
            self.err(
                Diagnostic::error("E1014", "operands of different lengths cannot be broadcast")
                    .with_primary(span, "array operands must have equal length")
                    .with_rule("§11 operands"),
            );
            return;
        }
        for i in 0..width {
            let group: Vec<(u32, Span)> = lists
                .iter()
                .map(|l| if l.len() == 1 { l[0] } else { l[i] })
                .collect();
            if !self.use_qubits(&group, &format!("`{}`", gate.name)) {
                continue;
            }
            let qubits: Vec<u32> = group.iter().map(|(q, _)| *q).collect();
            let op = match kind {
                Some(k) => OpKind::Gate {
                    gate: k,
                    params: pvals.clone(),
                    qubits,
                },
                None => OpKind::Reset { qubit: qubits[0] },
            };
            ops.push(Op::new(op).with_span(src_span(span)));
        }
    }

    /// Expand a call to a module or unitary (§11: calls are inlined).
    ///
    /// `bind` is the name of the `let` that receives the result, if any. The
    /// returned [`CallResult`] is the callee's `return` value, already alive
    /// again in the caller; the caller decides who owns it.
    fn call(
        &mut self,
        c: &CallExpr,
        span: Span,
        frame: Frame<'f>,
        bind: Option<&Ident>,
        out: &mut Vec<Op>,
    ) -> Option<CallResult> {
        let callee = &c.callee;
        let Some(target) = self.index.callables.get(callee.name.as_str()).copied() else {
            self.err(
                Diagnostic::error(
                    "E1009",
                    format!("cannot find module or unitary `{}`", callee.name),
                )
                .with_primary(callee.span, "not declared"),
            );
            return None;
        };
        let (params, body, decl_span, decl_name, generics, ret): (
            &[Param],
            &Block,
            Span,
            &Ident,
            &[Ident],
            Option<&Type>,
        ) = match target {
            Callable::Module(m) => (
                &m.params,
                &m.body,
                m.span,
                &m.name,
                &m.generics,
                m.ret.as_ref(),
            ),
            Callable::Unitary(u) => (&u.params, &u.body, u.span, &u.name, &[], None),
        };
        self.facts
            .definitions
            .insert(key(callee.span), decl_name.span);
        if self.call_stack.iter().any(|c| c == &callee.name) {
            self.err(
                Diagnostic::error("E1007", format!("recursive call to `{}`", callee.name))
                    .with_primary(callee.span, "recursion")
                    .with_rule("§11 calls are inlined"),
            );
            return None;
        }
        if c.adjoint && matches!(target, Callable::Module(_)) {
            self.err(
                Diagnostic::error(
                    "E1003",
                    format!(
                        "`adjoint` requires a `unitary`, but `{}` is a `module`",
                        callee.name
                    ),
                )
                .with_primary(callee.span, "not unitary")
                .with_secondary(decl_name.span, "declared as `module` here")
                .with_note("measurement, reset, loss and discard are not invertible in general")
                .with_rule("§5.4, §6.2"),
            );
            return None;
        }
        if let Callable::Module(m) = target {
            if frame.unitary.is_some() {
                self.forbid_in_unitary(
                    frame,
                    Effect::Allocate,
                    span,
                    &format!("calling module `{}`", m.name.name),
                );
                return None;
            }
        }
        if bind.is_some() && ret.is_none() {
            let kind = match target {
                Callable::Module(_) => "module",
                Callable::Unitary(_) => "unitary",
            };
            self.err(
                Diagnostic::error(
                    "E1014",
                    format!("{kind} `{}` returns no value to bind", callee.name),
                )
                .with_primary(callee.span, "has no result type")
                .with_secondary(decl_name.span, "declared here")
                .with_note(format!("call it as a statement: `{}(…);`", callee.name))
                .with_rule("§11 call results"),
            );
            return None;
        }
        if c.args.len() != params.len() {
            self.err(
                Diagnostic::error(
                    "E1015",
                    format!(
                        "`{}` takes {} argument(s), found {}",
                        callee.name,
                        params.len(),
                        c.args.len()
                    ),
                )
                .with_primary(span, "wrong number of arguments")
                .with_secondary(decl_name.span, "declared here"),
            );
            return None;
        }
        let mut callee_scope = self.instantiate(c, generics, decl_name)?;

        // Parameter sizes may depend on the generic constants: evaluate them
        // in the callee's scope, not the caller's.
        let caller_scopes = std::mem::replace(&mut self.scopes, vec![callee_scope]);
        let mut sizes = Vec::with_capacity(params.len());
        for p in params {
            sizes.push(match (&p.ty.base, &p.ty.size) {
                (BaseType::Qubit, Some(e)) => self.const_uint(e, "a parameter size"),
                _ => Some(1),
            });
        }
        callee_scope = std::mem::replace(&mut self.scopes, caller_scopes)
            .pop()
            .expect("the callee scope was just pushed");

        // Bind arguments in a fresh scope stack (callees do not see caller names).
        let mut moved = Vec::new();
        let mut inout = Vec::new();
        let mut all_args: Vec<(u32, Span)> = Vec::new();
        for ((p, a), want) in params.iter().zip(&c.args).zip(sizes) {
            match p.ty.base {
                BaseType::Qubit => {
                    let want = want? as usize;
                    let qs = self.qubits(a)?;
                    if qs.len() != want {
                        self.err(
                            Diagnostic::error(
                                "E1014",
                                format!(
                                    "parameter `{}` expects {want} qubit(s), argument has {}",
                                    p.name.name,
                                    qs.len()
                                ),
                            )
                            .with_primary(a.span(), "size mismatch")
                            .with_secondary(p.span, "parameter declared here"),
                        );
                        return None;
                    }
                    all_args.extend(qs.iter().copied());
                    let ids: Vec<u32> = qs.iter().map(|(q, _)| *q).collect();
                    match p.mode {
                        ParamMode::In => moved.extend(ids.iter().copied()),
                        _ => inout.extend(ids.iter().copied()),
                    }
                    callee_scope.names.insert(
                        p.name.name.clone(),
                        Binding::Qubits {
                            ids,
                            array: p.ty.size.is_some(),
                            def: p.name.span,
                            epoch: self.epoch,
                        },
                    );
                }
                BaseType::Bit => {
                    let Operand::Name { name, .. } = a else {
                        self.err(
                            Diagnostic::error("E1014", "bit arguments must be names")
                                .with_primary(a.span(), "expected a bit binding"),
                        );
                        return None;
                    };
                    let Some(Binding::Bits { bits, array, .. }) = self.resolve(name) else {
                        self.err(
                            Diagnostic::error("E1014", format!("`{}` is not a bit", name.name))
                                .with_primary(a.span(), "expected bits"),
                        );
                        return None;
                    };
                    callee_scope.names.insert(
                        p.name.name.clone(),
                        Binding::Bits {
                            bits,
                            array,
                            def: p.name.span,
                        },
                    );
                }
                BaseType::Uint | BaseType::Bool => {
                    let Operand::Name { name, index, .. } = a else {
                        self.err(
                            Diagnostic::error("E1014", "classical arguments must be names")
                                .with_primary(a.span(), "expected a constant"),
                        );
                        return None;
                    };
                    let Some(Eval::Const(value)) = self.eval_name(name, index.as_deref(), a.span())
                    else {
                        self.err(
                            Diagnostic::error(
                                "E1010",
                                "classical arguments must be compile-time constants",
                            )
                            .with_primary(a.span(), "not constant"),
                        );
                        return None;
                    };
                    callee_scope.names.insert(
                        p.name.name.clone(),
                        Binding::Const {
                            value,
                            def: p.name.span,
                        },
                    );
                }
            }
        }
        if !self.use_qubits(&all_args, &format!("call to `{}`", callee.name)) {
            return None;
        }

        let saved_scopes = std::mem::replace(&mut self.scopes, vec![callee_scope]);
        self.call_stack.push(callee.name.clone());
        self.prefixes.push(format!("{}.", callee.name));
        let mut body_ops = Vec::new();
        let result = match target {
            Callable::Module(m) => {
                let (stmts, ret_stmt) = split_return(&body.stmts);
                self.block_stmts(stmts, Frame { unitary: None }, &mut body_ops);
                self.module_return(m, ret_stmt)
            }
            Callable::Unitary(u) => {
                self.block_stmts(&body.stmts, Frame { unitary: Some(u) }, &mut body_ops);
                None
            }
        };
        self.pop_scope(closing(decl_span));
        self.prefixes.pop();
        self.call_stack.pop();
        self.scopes = saved_scopes;

        // Post-conditions on parameters.
        for q in &moved {
            if self.qstate[*q as usize] == QState::Alive {
                let name = self.circuit.qubits[*q as usize].name.clone();
                self.err(
                    Diagnostic::error(
                        "E1005",
                        format!(
                            "`in` argument `{name}` is never released by `{}`",
                            callee.name
                        ),
                    )
                    .with_primary(span, "ownership transferred here")
                    .with_secondary(decl_name.span, "callee must discard or return it")
                    .with_rule("§11 `in` transfers ownership"),
                );
            }
            self.qstate[*q as usize] = QState::Ended(EndKind::Transferred, span);
        }
        for q in &inout {
            if let QState::Ended(kind, at) = self.qstate[*q as usize] {
                let name = self.circuit.qubits[*q as usize].name.clone();
                self.err(
                    Diagnostic::error(
                        "E1001",
                        format!("`{}` ends `inout` argument `{name}`", callee.name),
                    )
                    .with_primary(at, format!("{} here", kind.verb()))
                    .with_secondary(span, "borrowed here; it must be returned to the caller")
                    .with_rule("§11 `inout` provides exclusive access with return"),
                );
            }
        }
        // A returned qubit is a live capability again, now held by the caller
        // (it may be a fresh qubit of the callee or an `in` argument passed
        // through).
        if let Some(CallResult::Qubits { ids, .. }) = &result {
            self.epoch += 1;
            for q in ids {
                self.qstate[*q as usize] = QState::Alive;
                // A returned `inout` argument was already reported (E1001):
                // keep the caller's name usable to avoid cascades.
                if !inout.contains(q) {
                    self.revived[*q as usize] = Some((self.epoch, span));
                }
            }
        }

        let mut inlined = if c.adjoint {
            let mut rev = Vec::with_capacity(body_ops.len());
            for op in body_ops.into_iter().rev() {
                if let OpKind::Gate {
                    gate,
                    params,
                    qubits,
                } = op.kind
                {
                    let (g, p) = gate.adjoint(&params);
                    rev.push(Op::gate_p(g, p, qubits));
                }
            }
            rev
        } else {
            body_ops
        };
        for op in &mut inlined {
            set_span_deep(op, src_span(span));
        }
        out.extend(inlined);
        result
    }

    /// The generic constants of a callee, bound to the call's arguments.
    fn instantiate(
        &mut self,
        c: &CallExpr,
        generics: &[Ident],
        decl_name: &Ident,
    ) -> Option<Scope> {
        if c.generic_args.len() != generics.len() {
            let at = match (c.generic_args.first(), c.generic_args.last()) {
                (Some(first), Some(last)) => first.span().to(last.span()),
                _ => c.callee.span,
            };
            let mut d = Diagnostic::error(
                "E1015",
                format!(
                    "`{}` takes {} generic argument(s), found {}",
                    c.callee.name,
                    generics.len(),
                    c.generic_args.len()
                ),
            )
            .with_primary(at, "wrong number of generic arguments")
            .with_secondary(decl_name.span, "declared here")
            .with_rule("§11 call");
            if c.generic_args.is_empty() {
                let names: Vec<&str> = generics.iter().map(|g| g.name.as_str()).collect();
                d = d.with_note(format!(
                    "instantiate it explicitly: `{}<{}>(…)`",
                    c.callee.name,
                    names.join(", ")
                ));
            }
            self.err(d);
            return None;
        }
        let mut scope = Scope::default();
        for (g, a) in generics.iter().zip(&c.generic_args) {
            let value = match a {
                GenericArg::Int(i) => i64::try_from(i.value).unwrap_or(i64::MAX),
                GenericArg::Name(n) => match self.eval_name(n, None, n.span)? {
                    Eval::Const(Value::Int(v)) if v >= 0 => v,
                    Eval::Const(v) => {
                        self.err(
                            Diagnostic::error(
                                "E1014",
                                format!(
                                    "generic argument must be a non-negative integer, found {v}"
                                ),
                            )
                            .with_primary(n.span, "expected uint")
                            .with_secondary(g.span, "generic parameter declared here"),
                        );
                        return None;
                    }
                    Eval::Runtime(_) => {
                        self.err(
                            Diagnostic::error(
                                "E1010",
                                "a generic argument must be a compile-time constant",
                            )
                            .with_primary(n.span, "depends on a measurement result")
                            .with_rule("§11: elaborated statically"),
                        );
                        return None;
                    }
                },
            };
            scope.names.insert(
                g.name.clone(),
                Binding::Const {
                    value: Value::Int(value),
                    def: g.span,
                },
            );
        }
        Some(scope)
    }

    /// `let name = M(…);`: the current scope takes ownership of the result.
    fn bind_result(&mut self, name: &Ident, c: &CallExpr, result: CallResult) {
        match result {
            CallResult::Qubits { ids, array } => {
                let scope = self.scopes.last_mut().expect("scope stack is never empty");
                for (i, q) in ids.iter().enumerate() {
                    // Inputs of the top-level module are checked by the
                    // parameter post-conditions instead.
                    if self.circuit.qubits[*q as usize].input {
                        continue;
                    }
                    scope.owned.push(Owned {
                        id: *q,
                        origin: name.span,
                        name: if array {
                            format!("{}[{i}]", name.name)
                        } else {
                            name.name.clone()
                        },
                        bound: true,
                    });
                }
                let ty = if array {
                    format!("qubit[{}]", ids.len())
                } else {
                    "qubit".to_owned()
                };
                self.declare(
                    name,
                    Binding::Qubits {
                        ids,
                        array,
                        def: name.span,
                        epoch: self.epoch,
                    },
                    format!(
                        "```qfhdl\nlet {}: {ty} = {}(…)\n```\nQubit returned by a module call, now owned by this scope: release it with `discard` or `return`.",
                        name.name, c.callee.name
                    ),
                );
            }
            CallResult::Bits { bits, array } => {
                let ty = if array {
                    format!("bit[{}]", bits.len())
                } else {
                    "bit".to_owned()
                };
                self.declare(
                    name,
                    Binding::Bits {
                        bits,
                        array,
                        def: name.span,
                    },
                    format!(
                        "```qfhdl\nlet {}: {ty} = {}(…)\n```\nClassical result of a module call.",
                        name.name, c.callee.name
                    ),
                );
            }
        }
    }

    /// A call used as a statement drops its result. Classical results may be
    /// ignored; a qubit result would leak (E1005).
    fn drop_result(&mut self, c: &CallExpr, result: CallResult, span: Span) {
        let CallResult::Qubits { ids, .. } = result else {
            return;
        };
        let insert_at = c.span.start as usize;
        self.err(
            Diagnostic::error(
                "E1005",
                format!(
                    "the qubit returned by `{}` is never released",
                    c.callee.name
                ),
            )
            .with_primary(c.span, "result dropped here")
            .with_note(
                "bind it with `let` and close it with `discard` (or transfer it with `return`)",
            )
            .with_rule("§6.2 linear ownership; §11 call results")
            .with_suggestion(Suggestion {
                message: "bind the result with `let`".into(),
                edits: vec![TextEdit {
                    span: Span::new(insert_at, insert_at),
                    text: "let result = ".into(),
                }],
                verified: false,
            }),
        );
        // Avoid cascades.
        for q in ids {
            self.qstate[q as usize] = QState::Ended(EndKind::Discarded, span);
        }
    }
}

/// Split a trailing `return` off a module body.
fn split_return(stmts: &[Stmt]) -> (&[Stmt], Option<&Stmt>) {
    match stmts.split_last() {
        Some((last, rest)) if matches!(last.kind, StmtKind::Return { .. }) => (rest, Some(last)),
        _ => (stmts, None),
    }
}

fn set_span_deep(op: &mut Op, span: Option<SrcSpan>) {
    op.span = span;
    if let OpKind::If {
        then_ops, else_ops, ..
    } = &mut op.kind
    {
        for o in then_ops.iter_mut().chain(else_ops.iter_mut()) {
            set_span_deep(o, span);
        }
    }
}

fn closing(block: Span) -> Span {
    let end = block.end as usize;
    Span::new(end.saturating_sub(1), end)
}

fn collect_qubits(ops: &[Op], out: &mut HashSet<u32>) {
    for o in ops {
        match &o.kind {
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                collect_qubits(then_ops, out);
                collect_qubits(else_ops, out);
            }
            k => out.extend(k.qubits()),
        }
    }
}

fn map_binop(op: BinaryOp) -> BinOp {
    match op {
        BinaryOp::Or => BinOp::Or,
        BinaryOp::And => BinOp::And,
        BinaryOp::Eq => BinOp::Eq,
        BinaryOp::Ne => BinOp::Ne,
        BinaryOp::Le => BinOp::Le,
        BinaryOp::Ge => BinOp::Ge,
        BinaryOp::Lt => BinOp::Lt,
        BinaryOp::Gt => BinOp::Gt,
        BinaryOp::Add => BinOp::Add,
        BinaryOp::Sub => BinOp::Sub,
        BinaryOp::Mul => BinOp::Mul,
        BinaryOp::Div => BinOp::Div,
    }
}

/// Levenshtein distance (for "did you mean" suggestions).
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != *cb))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

// ─────────────────────────────────────────────────────────────────────────────
// Module and unitary entry points
// ─────────────────────────────────────────────────────────────────────────────

/// Elaborate a module with concrete generic arguments.
pub(crate) fn module(
    index: &Index<'_>,
    m: &ModuleDecl,
    args: &[u64],
) -> (Option<Elaborated>, Vec<Diagnostic>, Facts) {
    let mut e = Elaborator::new(index, &m.name.name);
    if args.len() != m.generics.len() {
        let d = Diagnostic::error(
            "E4005",
            format!(
                "`{}` expects {} generic argument(s), found {}",
                m.name.name,
                m.generics.len(),
                args.len()
            ),
        )
        .with_primary(m.name.span, "declared here");
        return (None, vec![d], Facts::default());
    }
    for (g, v) in m.generics.iter().zip(args) {
        let value = Value::Int(i64::try_from(*v).unwrap_or(i64::MAX));
        e.declare(
            g,
            Binding::Const { value, def: g.span },
            format!(
                "```qfhdl\nconst {}: uint = {v}\n```\nGeneric constant, elaborated statically.",
                g.name
            ),
        );
    }
    // Parameters: qubit parameters of a top-level module are caller-provided inputs.
    let mut inputs_end = Vec::new();
    for p in &m.params {
        match p.ty.base {
            BaseType::Qubit => {
                let n = match &p.ty.size {
                    None => None,
                    Some(sz) => match e.const_uint(sz, "a parameter size") {
                        Some(n) => Some(n as usize),
                        None => continue,
                    },
                };
                let ids: Vec<u32> = match n {
                    None => vec![e.alloc(p.name.name.clone(), None, true, p.span)],
                    Some(n) => (0..n)
                        .map(|i| e.alloc(format!("{}[{i}]", p.name.name), None, true, p.span))
                        .collect(),
                };
                inputs_end.push((p, ids.clone()));
                let mode = match p.mode {
                    ParamMode::In => "in",
                    ParamMode::Inout => "inout",
                    ParamMode::Default => "",
                };
                e.declare(
                    &p.name,
                    Binding::Qubits {
                        ids,
                        array: n.is_some(),
                        def: p.name.span,
                        epoch: e.epoch,
                    },
                    format!(
                        "```qfhdl\n{mode} qubit {}\n```\nQubit provided by the caller.",
                        p.name.name
                    ),
                );
            }
            _ => {
                e.err(
                    Diagnostic::error(
                        "E1018",
                        "classical parameters of a top-level module have no source of values",
                    )
                    .with_primary(p.span, "not supported at the top level")
                    .with_note("use a generic `const` parameter instead"),
                );
            }
        }
    }

    let mut ops = Vec::new();
    let (body, ret_stmt) = split_return(&m.body.stmts);
    e.block_stmts(body, Frame { unitary: None }, &mut ops);
    e.circuit.ops = ops;
    match e.module_return(m, ret_stmt) {
        Some(CallResult::Qubits { ids, .. }) => e.circuit.output = Output::Qubits(ids),
        Some(CallResult::Bits { bits, .. }) => e.circuit.output = Output::Bits(bits),
        None => {}
    }

    // Parameter post-conditions at the module boundary.
    for (p, ids) in &inputs_end {
        for q in ids {
            let st = e.qstate[*q as usize];
            match (p.mode, st) {
                (ParamMode::In, QState::Alive) => {
                    let name = e.circuit.qubits[*q as usize].name.clone();
                    e.err(
                        Diagnostic::error(
                            "E1005",
                            format!("`in` parameter `{name}` is never released"),
                        )
                        .with_primary(p.span, "ownership received here")
                        .with_note("discard it or return it")
                        .with_rule("§11 `in` transfers ownership"),
                    );
                }
                (ParamMode::Inout | ParamMode::Default, QState::Ended(kind, at))
                    if kind != EndKind::Returned =>
                {
                    let name = e.circuit.qubits[*q as usize].name.clone();
                    e.err(
                        Diagnostic::error("E1001", format!("`inout` parameter `{name}` is {} but must be returned to the caller", kind.verb()))
                            .with_primary(at, "ends here")
                            .with_secondary(p.span, "declared `inout` (the default for qubits)"),
                    );
                }
                _ => {}
            }
        }
    }
    e.pop_scope(closing(m.body.span));

    let (circuit, ports, diags, facts) = e.into_parts();
    let effects = circuit.effects();
    let ok = !diags.iter().any(Diagnostic::is_error);
    (
        ok.then_some(Elaborated {
            circuit,
            ports,
            effects,
        }),
        diags,
        facts,
    )
}

impl Elaborator<'_> {
    /// Check the trailing `return` of a module body against its result type
    /// (E1011, E1012) and evaluate it, in the module's own scope.
    fn module_return(&mut self, m: &ModuleDecl, ret_stmt: Option<&Stmt>) -> Option<CallResult> {
        match (ret_stmt, &m.ret) {
            (Some(s), None) => {
                self.err(
                    Diagnostic::error(
                        "E1011",
                        format!(
                            "module `{}` declares no result type but returns a value",
                            m.name.name
                        ),
                    )
                    .with_primary(s.span, "unexpected `return`")
                    .with_note("add `-> bit[…]` or `-> qubit` to the signature"),
                );
                None
            }
            (None, Some(ty)) => {
                self.err(
                    Diagnostic::error(
                        "E1012",
                        format!("module `{}` must end with `return`", m.name.name),
                    )
                    .with_primary(ty.span, "result type declared here")
                    .with_secondary(closing(m.body.span), "body ends without `return`"),
                );
                None
            }
            (Some(s), Some(ty)) => {
                let StmtKind::Return { value } = &s.kind else {
                    unreachable!("split_return yields only `return` statements")
                };
                let result = self.return_value(value, ty, s.span);
                self.record_effects(s.span, &[], EffectSet::EMPTY);
                result
            }
            (None, None) => None,
        }
    }

    fn return_value(&mut self, value: &Operand, ty: &Type, span: Span) -> Option<CallResult> {
        let want_len = match &ty.size {
            None => 1usize,
            Some(e) => self.const_uint(e, "a result size")? as usize,
        };
        match ty.base {
            BaseType::Bit => {
                let mut bits = Vec::new();
                if !self.collect_bits(value, &mut bits) {
                    return None;
                }
                if bits.len() != want_len {
                    self.err(
                        Diagnostic::error(
                            "E1011",
                            format!(
                                "returns {} bit(s) but the module declares {}",
                                bits.len(),
                                want_len
                            ),
                        )
                        .with_primary(value.span(), "size mismatch")
                        .with_secondary(ty.span, "declared here"),
                    );
                    return None;
                }
                Some(CallResult::Bits {
                    bits,
                    array: ty.size.is_some(),
                })
            }
            BaseType::Qubit => {
                let qs = self.qubits(value)?;
                if !self.use_qubits(&qs, "return") {
                    return None;
                }
                if qs.len() != want_len {
                    self.err(
                        Diagnostic::error(
                            "E1011",
                            format!(
                                "returns {} qubit(s) but the module declares {}",
                                qs.len(),
                                want_len
                            ),
                        )
                        .with_primary(value.span(), "size mismatch")
                        .with_secondary(ty.span, "declared here"),
                    );
                    return None;
                }
                for (q, _) in &qs {
                    self.qstate[*q as usize] = QState::Ended(EndKind::Returned, span);
                }
                Some(CallResult::Qubits {
                    ids: qs.into_iter().map(|(q, _)| q).collect(),
                    array: ty.size.is_some(),
                })
            }
            BaseType::Uint | BaseType::Bool => {
                self.err(
                    Diagnostic::error(
                        "E1014",
                        format!(
                            "modules return `bit` or `qubit` values, not `{}`",
                            ty.base.as_str()
                        ),
                    )
                    .with_primary(ty.span, "unsupported result type"),
                );
                None
            }
        }
    }

    fn collect_bits(&mut self, op: &Operand, out: &mut Vec<u32>) -> bool {
        match op {
            Operand::List { items, .. } => items.iter().all(|i| self.collect_bits(i, out)),
            Operand::Name { name, index, span } => match self.resolve(name) {
                Some(Binding::Bits { bits, array, .. }) => match (index, array) {
                    (None, _) => {
                        out.extend(bits);
                        true
                    }
                    (Some(ix), true) => match self.const_index(ix, bits.len(), &name.name) {
                        Some(i) => {
                            out.push(bits[i]);
                            true
                        }
                        None => false,
                    },
                    (Some(_), false) => {
                        self.err(
                            Diagnostic::error("E1014", "a single bit cannot be indexed")
                                .with_primary(*span, "not a register"),
                        );
                        false
                    }
                },
                Some(_) => {
                    self.err(
                        Diagnostic::error("E1014", format!("`{}` is not a bit value", name.name))
                            .with_primary(*span, "expected the result of `measure`"),
                    );
                    false
                }
                None => false,
            },
        }
    }
}

/// Check a `unitary` declaration in isolation (parameters become inputs).
pub(crate) fn unitary(index: &Index<'_>, u: &UnitaryDecl) -> (Vec<Diagnostic>, Facts) {
    let mut e = Elaborator::new(index, &u.name.name);
    e.call_stack.push(u.name.name.clone());
    for p in &u.params {
        if p.ty.base != BaseType::Qubit {
            e.err(
                Diagnostic::error(
                    "E1018",
                    "classical parameters of `unitary` blocks are not part of the core",
                )
                .with_primary(
                    p.span,
                    "user-defined parameterized gates are outside the initial core",
                )
                .with_rule("§11"),
            );
            continue;
        }
        let ids: Vec<u32> = match &p.ty.size {
            None => vec![e.alloc(p.name.name.clone(), None, true, p.span)],
            Some(sz) => match e.const_uint(sz, "a parameter size") {
                Some(n) => (0..n)
                    .map(|i| e.alloc(format!("{}[{i}]", p.name.name), None, true, p.span))
                    .collect(),
                None => continue,
            },
        };
        let mode = if p.mode == ParamMode::In {
            "in"
        } else {
            "inout"
        };
        e.declare(
            &p.name,
            Binding::Qubits {
                ids,
                array: p.ty.size.is_some(),
                def: p.name.span,
                epoch: e.epoch,
            },
            format!(
                "```qfhdl\n{mode} qubit {}\n```\nParameter of a unitary block.",
                p.name.name
            ),
        );
    }
    let frame = Frame { unitary: Some(u) };
    let mut ops = Vec::new();
    e.block_stmts(&u.body.stmts, frame, &mut ops);
    e.pop_scope(closing(u.body.span));
    let (_, _, diags, facts) = e.into_parts();
    (diags, facts)
}

pub(crate) fn merge_facts(into: &mut Facts, other: Facts) {
    into.merge(other);
}
