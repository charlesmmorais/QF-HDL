//! Structured circuit representation.
//!
//! A [`Circuit`] is the result of elaboration: generics are resolved, `for` loops
//! are unrolled and unitary calls inlined. Classical control stays structured
//! (`If`) so that both branches remain visible to the scheduler and verifier.
//!
//! The same type describes *logical* programs (qubit indices are program
//! identities) and *physical* plans (qubit indices are fabric sites).

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::effects::{Effect, EffectSet};

/// Byte span into a source file (half-open).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct SrcSpan {
    pub start: u32,
    pub end: u32,
}

impl SrcSpan {
    pub fn new(start: usize, end: usize) -> Self {
        SrcSpan {
            start: start as u32,
            end: end as u32,
        }
    }
}

/// Elementary gates known to the core language (manuscript §11 `gate_name`),
/// plus the adjoints `sdg`/`tdg` produced by `adjoint` derivation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GateKind {
    H,
    X,
    Y,
    Z,
    S,
    Sdg,
    T,
    Tdg,
    Rx,
    Ry,
    Rz,
    Cx,
    Cz,
    Swap,
}

impl GateKind {
    pub const ALL: [GateKind; 14] = [
        GateKind::H,
        GateKind::X,
        GateKind::Y,
        GateKind::Z,
        GateKind::S,
        GateKind::Sdg,
        GateKind::T,
        GateKind::Tdg,
        GateKind::Rx,
        GateKind::Ry,
        GateKind::Rz,
        GateKind::Cx,
        GateKind::Cz,
        GateKind::Swap,
    ];

    pub fn name(self) -> &'static str {
        match self {
            GateKind::H => "h",
            GateKind::X => "x",
            GateKind::Y => "y",
            GateKind::Z => "z",
            GateKind::S => "s",
            GateKind::Sdg => "sdg",
            GateKind::T => "t",
            GateKind::Tdg => "tdg",
            GateKind::Rx => "rx",
            GateKind::Ry => "ry",
            GateKind::Rz => "rz",
            GateKind::Cx => "cx",
            GateKind::Cz => "cz",
            GateKind::Swap => "swap",
        }
    }

    pub fn from_name(s: &str) -> Option<GateKind> {
        GateKind::ALL.into_iter().find(|g| g.name() == s)
    }

    /// Number of qubit operands.
    pub fn arity(self) -> usize {
        match self {
            GateKind::Cx | GateKind::Cz | GateKind::Swap => 2,
            _ => 1,
        }
    }

    /// Number of real parameters.
    pub fn num_params(self) -> usize {
        match self {
            GateKind::Rx | GateKind::Ry | GateKind::Rz => 1,
            _ => 0,
        }
    }

    /// Adjoint gate and parameters (exact, no global-phase change).
    pub fn adjoint(self, params: &[f64]) -> (GateKind, Vec<f64>) {
        match self {
            GateKind::S => (GateKind::Sdg, vec![]),
            GateKind::Sdg => (GateKind::S, vec![]),
            GateKind::T => (GateKind::Tdg, vec![]),
            GateKind::Tdg => (GateKind::T, vec![]),
            GateKind::Rx | GateKind::Ry | GateKind::Rz => {
                (self, params.iter().map(|p| -p).collect())
            }
            g => (g, params.to_vec()),
        }
    }

    /// The fabric capability name this gate requires (`sdg` requires `s`, etc.).
    pub fn capability(self) -> &'static str {
        match self {
            GateKind::Sdg => "s",
            GateKind::Tdg => "t",
            g => g.name(),
        }
    }

    pub fn is_two_qubit(self) -> bool {
        self.arity() == 2
    }
}

impl fmt::Display for GateKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Classical expression evaluated at run time over measured bits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum CExpr {
    Int {
        v: i64,
    },
    Bool {
        v: bool,
    },
    /// A single classical bit.
    Bit {
        bit: u32,
    },
    /// A bit register read as an unsigned integer, little-endian (element 0 = LSB).
    Reg {
        bits: Vec<u32>,
    },
    Unary {
        op: UnOp,
        e: Box<CExpr>,
    },
    Binary {
        op: BinOp,
        a: Box<CExpr>,
        b: Box<CExpr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
    And,
    Or,
}

impl BinOp {
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Le => "<=",
            BinOp::Ge => ">=",
            BinOp::Lt => "<",
            BinOp::Gt => ">",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }
}

impl CExpr {
    /// Evaluate with integer semantics (booleans are 0/1). Short-circuit for `&&`/`||`.
    pub fn eval(&self, bits: &[u8]) -> i64 {
        match self {
            CExpr::Int { v } => *v,
            CExpr::Bool { v } => i64::from(*v),
            CExpr::Bit { bit } => i64::from(bits[*bit as usize]),
            CExpr::Reg { bits: r } => r.iter().enumerate().fold(0i64, |acc, (i, b)| {
                acc | (i64::from(bits[*b as usize]) << i)
            }),
            CExpr::Unary { op, e } => {
                let v = e.eval(bits);
                match op {
                    UnOp::Neg => v.wrapping_neg(),
                    UnOp::Not => i64::from(v == 0),
                }
            }
            CExpr::Binary { op, a, b } => {
                if *op == BinOp::And {
                    return i64::from(a.eval(bits) != 0 && b.eval(bits) != 0);
                }
                if *op == BinOp::Or {
                    return i64::from(a.eval(bits) != 0 || b.eval(bits) != 0);
                }
                let (x, y) = (a.eval(bits), b.eval(bits));
                match op {
                    BinOp::Add => x.wrapping_add(y),
                    BinOp::Sub => x.wrapping_sub(y),
                    BinOp::Mul => x.wrapping_mul(y),
                    BinOp::Div => {
                        if y == 0 {
                            0
                        } else {
                            x / y
                        }
                    }
                    BinOp::Eq => i64::from(x == y),
                    BinOp::Ne => i64::from(x != y),
                    BinOp::Le => i64::from(x <= y),
                    BinOp::Ge => i64::from(x >= y),
                    BinOp::Lt => i64::from(x < y),
                    BinOp::Gt => i64::from(x > y),
                    BinOp::And | BinOp::Or => unreachable!(),
                }
            }
        }
    }

    pub fn truthy(&self, bits: &[u8]) -> bool {
        self.eval(bits) != 0
    }

    /// Classical bits this expression reads.
    pub fn bits_read(&self, out: &mut Vec<u32>) {
        match self {
            CExpr::Int { .. } | CExpr::Bool { .. } => {}
            CExpr::Bit { bit } => out.push(*bit),
            CExpr::Reg { bits } => out.extend_from_slice(bits),
            CExpr::Unary { e, .. } => e.bits_read(out),
            CExpr::Binary { a, b, .. } => {
                a.bits_read(out);
                b.bits_read(out);
            }
        }
    }

    /// Render with bit names.
    pub fn render(&self, bit_names: &[String]) -> String {
        match self {
            CExpr::Int { v } => v.to_string(),
            CExpr::Bool { v } => v.to_string(),
            CExpr::Bit { bit } => bit_names
                .get(*bit as usize)
                .cloned()
                .unwrap_or_else(|| format!("c{bit}")),
            CExpr::Reg { bits } => {
                let names: Vec<String> = bits
                    .iter()
                    .map(|b| {
                        bit_names
                            .get(*b as usize)
                            .cloned()
                            .unwrap_or_else(|| format!("c{b}"))
                    })
                    .collect();
                format!("[{}]", names.join(", "))
            }
            CExpr::Unary { op, e } => match op {
                UnOp::Neg => format!("-{}", e.render(bit_names)),
                UnOp::Not => format!("!{}", e.render(bit_names)),
            },
            CExpr::Binary { op, a, b } => format!(
                "({} {} {})",
                a.render(bit_names),
                op.symbol(),
                b.render(bit_names)
            ),
        }
    }
}

/// Why an operation exists in a plan: written by the user, or inserted by the compiler.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// Directly from source.
    #[default]
    Source,
    /// Inserted by synthesis, with the strategy that produced it.
    Inserted {
        strategy: String,
        /// Index of the logical operation that motivated the insertion.
        for_op: Option<u32>,
        reason: String,
    },
    /// Decomposition of a non-native gate into native gates.
    Decomposed { from: String },
}

/// One operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    #[serde(flatten)]
    pub kind: OpKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<SrcSpan>,
    #[serde(default)]
    pub origin: Origin,
    /// Index of the logical operation this physical op realizes (physical plans).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logical: Option<u32>,
}

impl Op {
    pub fn new(kind: OpKind) -> Self {
        Op {
            kind,
            span: None,
            origin: Origin::Source,
            logical: None,
        }
    }
    pub fn with_span(mut self, span: Option<SrcSpan>) -> Self {
        self.span = span;
        self
    }
    pub fn with_origin(mut self, origin: Origin) -> Self {
        self.origin = origin;
        self
    }
    pub fn gate(g: GateKind, qubits: Vec<u32>) -> Self {
        Op::new(OpKind::Gate {
            gate: g,
            params: vec![],
            qubits,
        })
    }
    pub fn gate_p(g: GateKind, params: Vec<f64>, qubits: Vec<u32>) -> Self {
        Op::new(OpKind::Gate {
            gate: g,
            params,
            qubits,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum OpKind {
    Gate {
        gate: GateKind,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        params: Vec<f64>,
        qubits: Vec<u32>,
    },
    /// Z-basis measurement; the qubit stays alive, now conditioned on the result.
    Measure { qubit: u32, bit: u32 },
    /// Reset to |0⟩ (channel: trace out, then prepare |0⟩).
    Reset { qubit: u32 },
    /// Explicit end of the qubit's capability (partial trace).
    Discard { qubit: u32 },
    /// Coupler reconfiguration (effect R). Physical plans only.
    Configure { a: u32, b: u32, on: bool },
    /// Classically controlled block.
    If {
        cond: CExpr,
        then_ops: Vec<Op>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        else_ops: Vec<Op>,
    },
}

impl OpKind {
    /// Quantum operands touched directly (not including nested blocks).
    pub fn qubits(&self) -> Vec<u32> {
        match self {
            OpKind::Gate { qubits, .. } => qubits.clone(),
            OpKind::Measure { qubit, .. } | OpKind::Reset { qubit } | OpKind::Discard { qubit } => {
                vec![*qubit]
            }
            OpKind::Configure { a, b, .. } => vec![*a, *b],
            OpKind::If { .. } => vec![],
        }
    }

    pub fn effects(&self) -> EffectSet {
        match self {
            OpKind::Gate { .. } => EffectSet::single(Effect::Unitary),
            OpKind::Measure { .. } => EffectSet::single(Effect::Measure),
            OpKind::Reset { .. } | OpKind::Discard { .. } => {
                EffectSet::single(Effect::DiscardOrReset)
            }
            OpKind::Configure { .. } => EffectSet::single(Effect::Reconfigure),
            OpKind::If {
                then_ops, else_ops, ..
            } => {
                let mut s = EffectSet::single(Effect::ClassicalControlOrWait);
                for o in then_ops.iter().chain(else_ops) {
                    s = s.union(o.kind.effects());
                }
                s
            }
        }
    }
}

/// What a module returns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", content = "items", rename_all = "snake_case")]
pub enum Output {
    #[default]
    None,
    /// Classical bits, in order.
    Bits(Vec<u32>),
    /// Qubits whose ownership is transferred to the caller, in order.
    Qubits(Vec<u32>),
}

/// Metadata about a qubit line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QubitInfo {
    /// Display name (`q[2]`, `a`, or `site 3`).
    pub name: String,
    /// Exported placement label (`@port(data)` → `data[2]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// Provided by the caller (`in`/`inout` parameter) rather than allocated.
    #[serde(default)]
    pub input: bool,
}

/// A complete elaborated circuit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Circuit {
    pub name: String,
    pub qubits: Vec<QubitInfo>,
    pub bits: Vec<String>,
    pub ops: Vec<Op>,
    pub output: Output,
}

impl Circuit {
    pub fn new(name: impl Into<String>) -> Self {
        Circuit {
            name: name.into(),
            qubits: vec![],
            bits: vec![],
            ops: vec![],
            output: Output::None,
        }
    }

    pub fn num_qubits(&self) -> usize {
        self.qubits.len()
    }
    pub fn num_bits(&self) -> usize {
        self.bits.len()
    }

    /// Union of all effects in the circuit (allocation counted when any qubit is allocated).
    pub fn effects(&self) -> EffectSet {
        let mut s = EffectSet::EMPTY;
        if self.qubits.iter().any(|q| !q.input) {
            s.insert(Effect::Allocate);
        }
        for op in &self.ops {
            s = s.union(op.kind.effects());
        }
        s
    }

    /// Visit every operation (depth-first, including nested blocks).
    pub fn visit<'a>(&'a self, f: &mut impl FnMut(&'a Op)) {
        fn go<'a>(ops: &'a [Op], f: &mut impl FnMut(&'a Op)) {
            for op in ops {
                f(op);
                if let OpKind::If {
                    then_ops, else_ops, ..
                } = &op.kind
                {
                    go(then_ops, f);
                    go(else_ops, f);
                }
            }
        }
        go(&self.ops, f);
    }

    /// Count gates satisfying a predicate (both branches of conditionals counted).
    pub fn count_gates(&self, pred: impl Fn(GateKind) -> bool) -> usize {
        let mut n = 0;
        self.visit(&mut |op| {
            if let OpKind::Gate { gate, .. } = &op.kind {
                if pred(*gate) {
                    n += 1;
                }
            }
        });
        n
    }

    pub fn num_measurements(&self) -> usize {
        let mut n = 0;
        self.visit(&mut |op| {
            if matches!(op.kind, OpKind::Measure { .. }) {
                n += 1;
            }
        });
        n
    }

    /// Whether the circuit has classical feedback or mid-circuit measurement followed by quantum ops.
    pub fn is_dynamic(&self) -> bool {
        let mut dynamic = false;
        self.visit(&mut |op| {
            if matches!(op.kind, OpKind::If { .. } | OpKind::Reset { .. }) {
                dynamic = true;
            }
        });
        if dynamic {
            return true;
        }
        // Any gate after a measurement on the same qubit?
        let mut measured = vec![false; self.qubits.len()];
        for op in &self.ops {
            match &op.kind {
                OpKind::Measure { qubit, .. } => measured[*qubit as usize] = true,
                OpKind::Gate { qubits, .. } if qubits.iter().any(|q| measured[*q as usize]) => {
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Human-readable listing.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        fn line(out: &mut String, c: &Circuit, op: &Op, indent: usize) {
            let pad = "    ".repeat(indent);
            let q = |i: &u32| {
                c.qubits
                    .get(*i as usize)
                    .map(|x| x.name.clone())
                    .unwrap_or_else(|| format!("q{i}"))
            };
            let b = |i: &u32| {
                c.bits
                    .get(*i as usize)
                    .cloned()
                    .unwrap_or_else(|| format!("c{i}"))
            };
            let tag = match &op.origin {
                Origin::Source => String::new(),
                Origin::Inserted { strategy, .. } => format!("   // + {strategy}"),
                Origin::Decomposed { from } => format!("   // ⤷ {from}"),
            };
            match &op.kind {
                OpKind::Gate {
                    gate,
                    params,
                    qubits,
                } => {
                    let ps = if params.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "({})",
                            params
                                .iter()
                                .map(|p| format!("{p:.6}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    };
                    let qs: Vec<String> = qubits.iter().map(q).collect();
                    out.push_str(&format!("{pad}{gate}{ps} {};{tag}\n", qs.join(", ")));
                }
                OpKind::Measure { qubit, bit } => {
                    out.push_str(&format!("{pad}{} = measure {};{tag}\n", b(bit), q(qubit)))
                }
                OpKind::Reset { qubit } => {
                    out.push_str(&format!("{pad}reset {};{tag}\n", q(qubit)))
                }
                OpKind::Discard { qubit } => {
                    out.push_str(&format!("{pad}discard {};{tag}\n", q(qubit)))
                }
                OpKind::Configure { a, b: bb, on } => out.push_str(&format!(
                    "{pad}configure {a} <-> {bb} {};{tag}\n",
                    if *on { "on" } else { "off" }
                )),
                OpKind::If {
                    cond,
                    then_ops,
                    else_ops,
                } => {
                    out.push_str(&format!("{pad}if {} {{\n", cond.render(&c.bits)));
                    for o in then_ops {
                        line(out, c, o, indent + 1);
                    }
                    if else_ops.is_empty() {
                        out.push_str(&format!("{pad}}}\n"));
                    } else {
                        out.push_str(&format!("{pad}}} else {{\n"));
                        for o in else_ops {
                            line(out, c, o, indent + 1);
                        }
                        out.push_str(&format!("{pad}}}\n"));
                    }
                }
            }
        }
        for op in &self.ops {
            line(&mut out, self, op, 0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cexpr_eval_short_circuit_and_registers() {
        let bits = [1u8, 0, 1];
        let reg = CExpr::Reg {
            bits: vec![0, 1, 2],
        };
        assert_eq!(reg.eval(&bits), 0b101);
        let e = CExpr::Binary {
            op: BinOp::Or,
            a: Box::new(CExpr::Bit { bit: 0 }),
            b: Box::new(CExpr::Binary {
                op: BinOp::Div,
                a: Box::new(CExpr::Int { v: 1 }),
                b: Box::new(CExpr::Int { v: 0 }),
            }),
        };
        assert!(e.truthy(&bits));
    }

    #[test]
    fn adjoint_rules() {
        assert_eq!(GateKind::S.adjoint(&[]).0, GateKind::Sdg);
        assert_eq!(GateKind::Rz.adjoint(&[0.5]).1, vec![-0.5]);
        assert_eq!(GateKind::Cx.adjoint(&[]).0, GateKind::Cx);
    }

    #[test]
    fn op_json_shape() {
        let op = Op::gate(GateKind::Cx, vec![0, 1]);
        let j = serde_json::to_string(&op).unwrap();
        assert!(
            j.contains(r#""op":"gate""#) && j.contains(r#""gate":"cx""#),
            "{j}"
        );
    }
}
