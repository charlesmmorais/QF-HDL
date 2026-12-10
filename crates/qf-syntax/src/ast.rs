//! Abstract syntax tree. Every node carries the [`Span`] of its source text.

use serde::{Deserialize, Serialize};

use crate::span::Span;

/// An identifier with its span.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub version: Option<Version>,
    pub decls: Vec<Decl>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "decl", rename_all = "snake_case")]
pub enum Decl {
    Module(ModuleDecl),
    Unitary(UnitaryDecl),
    Fabric(FabricDecl),
    Deploy(DeployDecl),
}

impl Decl {
    pub fn name(&self) -> &Ident {
        match self {
            Decl::Module(m) => &m.name,
            Decl::Unitary(u) => &u.name,
            Decl::Fabric(f) => &f.name,
            Decl::Deploy(d) => &d.module,
        }
    }

    pub fn span(&self) -> Span {
        match self {
            Decl::Module(m) => m.span,
            Decl::Unitary(u) => u.span,
            Decl::Fabric(f) => f.span,
            Decl::Deploy(d) => d.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleDecl {
    pub name: Ident,
    pub generics: Vec<Ident>,
    pub params: Vec<Param>,
    pub ret: Option<Type>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitaryDecl {
    pub name: Ident,
    pub params: Vec<Param>,
    pub body: Block,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamMode {
    /// No modifier.
    Default,
    /// `in`: ownership is transferred to the callee.
    In,
    /// `inout`: exclusive access, returned to the caller.
    Inout,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub mode: ParamMode,
    pub ty: Type,
    pub name: Ident,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseType {
    Qubit,
    Bit,
    Uint,
    Bool,
}

impl BaseType {
    pub fn as_str(self) -> &'static str {
        match self {
            BaseType::Qubit => "qubit",
            BaseType::Bit => "bit",
            BaseType::Uint => "uint",
            BaseType::Bool => "bool",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Type {
    pub base: BaseType,
    pub size: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

/// A declared qubit variable: `name[size] @port(label)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarDecl {
    pub name: Ident,
    pub size: Option<Expr>,
    pub port: Option<Ident>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LetValue {
    Measure(Operand),
    /// `let r = M(args);` binds the result of a module call.
    Call(CallExpr),
    Expr(Expr),
}

/// A call to a module or unitary: `adjoint U(q)`, `Ghz<3>(q)`, `Teleport(src)`.
///
/// Calls are expanded during elaboration. `generic_args` instantiates the
/// generic constants of the callee, in declaration order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallExpr {
    pub adjoint: bool,
    pub callee: Ident,
    pub generic_args: Vec<GenericArg>,
    pub args: Vec<Operand>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "stmt", rename_all = "snake_case")]
pub enum StmtKind {
    Qubit {
        vars: Vec<VarDecl>,
    },
    Let {
        name: Ident,
        value: LetValue,
    },
    Gate {
        gate: Ident,
        params: Vec<Expr>,
        operands: Vec<Operand>,
    },
    Call(CallExpr),
    If {
        cond: Expr,
        then_block: Block,
        else_block: Option<Block>,
    },
    For {
        var: Ident,
        start: Expr,
        end: Expr,
        body: Block,
    },
    Parallel {
        body: Block,
    },
    Return {
        value: Operand,
    },
    Discard {
        target: Operand,
    },
}

/// A quantum or classical operand: `a`, `q[i]`, or `[a, b]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operand {
    Name {
        name: Ident,
        index: Option<Box<Expr>>,
        span: Span,
    },
    List {
        items: Vec<Operand>,
        span: Span,
    },
}

impl Operand {
    pub fn span(&self) -> Span {
        match self {
            Operand::Name { span, .. } | Operand::List { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeUnit {
    Ns,
    Us,
    Ms,
    S,
}

impl TimeUnit {
    pub fn from_suffix(s: &str) -> Option<Self> {
        Some(match s {
            "ns" => TimeUnit::Ns,
            "us" => TimeUnit::Us,
            "ms" => TimeUnit::Ms,
            "s" => TimeUnit::S,
            _ => return None,
        })
    }

    /// Picoseconds per unit.
    pub fn picoseconds(self) -> u64 {
        match self {
            TimeUnit::Ns => 1_000,
            TimeUnit::Us => 1_000_000,
            TimeUnit::Ms => 1_000_000_000,
            TimeUnit::S => 1_000_000_000_000,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            TimeUnit::Ns => "ns",
            TimeUnit::Us => "us",
            TimeUnit::Ms => "ms",
            TimeUnit::S => "s",
        }
    }
}

/// A time literal. The exact decimal text is kept so that conversion to
/// integer picoseconds is exact (no binary floating point involved).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeLit {
    pub number: String,
    pub unit: TimeUnit,
}

impl TimeLit {
    /// Exact duration in picoseconds, or `None` if not an integer number of
    /// picoseconds or out of range.
    pub fn picoseconds(&self) -> Option<u64> {
        let (int, frac) = self.number.split_once('.').unwrap_or((&self.number, ""));
        let scale = self.unit.picoseconds();
        let digits = scale.ilog10() as usize;
        let frac = frac.trim_end_matches('0');
        if frac.len() > digits {
            return None;
        }
        let int: u64 = int.parse().ok()?;
        let frac_val: u64 = if frac.is_empty() {
            0
        } else {
            frac.parse::<u64>().ok()? * 10u64.pow((digits - frac.len()) as u32)
        };
        int.checked_mul(scale)?.checked_add(frac_val)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Le,
    Ge,
    Lt,
    Gt,
    Add,
    Sub,
    Mul,
    Div,
}

impl BinaryOp {
    pub fn as_str(self) -> &'static str {
        match self {
            BinaryOp::Or => "||",
            BinaryOp::And => "&&",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Le => "<=",
            BinaryOp::Ge => ">=",
            BinaryOp::Lt => "<",
            BinaryOp::Gt => ">",
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
        }
    }

    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Le | BinaryOp::Ge | BinaryOp::Lt | BinaryOp::Gt
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "expr", rename_all = "snake_case")]
pub enum ExprKind {
    /// Integer literal (exact text preserved).
    Int {
        text: String,
    },
    /// Decimal literal.
    Decimal {
        text: String,
    },
    Time(TimeLit),
    Pi,
    Bool {
        value: bool,
    },
    Name {
        name: Ident,
        index: Option<Box<Expr>>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Parenthesized expression (kept for faithful source mapping).
    Paren {
        inner: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricDecl {
    pub name: Ident,
    pub items: Vec<FabricItem>,
    pub span: Span,
}

/// An integer literal with span (site indices, counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntLit {
    pub value: u64,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "item", rename_all = "snake_case")]
pub enum FabricItem {
    Sites {
        count: IntLit,
        span: Span,
    },
    Connect {
        a: IntLit,
        b: IntLit,
        span: Span,
    },
    Native {
        names: Vec<Ident>,
        span: Span,
    },
    Switchable {
        a: IntLit,
        b: IntLit,
        initially_on: bool,
        span: Span,
    },
    Duration {
        name: Ident,
        value: TimeLit,
        value_span: Span,
        span: Span,
    },
    /// Revision-4 extension: per-capability error probability.
    Error {
        name: Ident,
        value: String,
        value_span: Span,
        span: Span,
    },
}

impl FabricItem {
    pub fn span(&self) -> Span {
        match self {
            FabricItem::Sites { span, .. }
            | FabricItem::Connect { span, .. }
            | FabricItem::Native { span, .. }
            | FabricItem::Switchable { span, .. }
            | FabricItem::Duration { span, .. }
            | FabricItem::Error { span, .. } => *span,
        }
    }
}

/// A generic argument of a `deploy` or a call: an integer or a constant name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GenericArg {
    Int(IntLit),
    Name(Ident),
}

impl GenericArg {
    pub fn span(&self) -> Span {
        match self {
            GenericArg::Int(i) => i.span,
            GenericArg::Name(n) => n.span,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeployDecl {
    pub module: Ident,
    pub generic_args: Vec<GenericArg>,
    pub fabric: Ident,
    pub rules: Vec<Rule>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum Rule {
    Place {
        label: Ident,
        index: Option<Expr>,
        site: IntLit,
        span: Span,
    },
    Require {
        expr: Expr,
        span: Span,
    },
    Prefer {
        metric: Ident,
        span: Span,
    },
}

impl Rule {
    pub fn span(&self) -> Span {
        match self {
            Rule::Place { span, .. } | Rule::Require { span, .. } | Rule::Prefer { span, .. } => {
                *span
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_literals_convert_exactly_to_picoseconds() {
        let t = |n: &str, u| TimeLit {
            number: n.into(),
            unit: u,
        };
        assert_eq!(t("2", TimeUnit::Us).picoseconds(), Some(2_000_000));
        assert_eq!(t("1.5", TimeUnit::Ns).picoseconds(), Some(1_500));
        assert_eq!(t("0.001", TimeUnit::Ns).picoseconds(), Some(1));
        assert_eq!(t("0.0001", TimeUnit::Ns).picoseconds(), None);
        assert_eq!(t("300", TimeUnit::Ns).picoseconds(), Some(300_000));
    }
}
