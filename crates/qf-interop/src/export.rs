//! QF-HDL circuit → OpenQASM 3.0.

use std::fmt::Write;

use qf_ir::{BinOp, CExpr, Circuit, Op, OpKind, Output, UnOp};
use serde::{Deserialize, Serialize};

use crate::angle::format_angle;
use crate::{InteropError, Report, Translation};

/// Export options.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportOptions {
    /// Emit `reset q;` after the declaration. OpenQASM 3 leaves the initial
    /// state of declared qubits to the implementation; QF-HDL allocates |0⟩.
    pub reset_allocated: bool,
    /// Declare the QF-HDL results as an `output bit[k] result;` register.
    pub declare_outputs: bool,
}

/// Export a circuit (logical, or a physical plan over sites) to OpenQASM 3.0.
pub fn to_openqasm3(c: &Circuit, opts: &ExportOptions) -> Result<Translation, InteropError> {
    let mut report = Report::default();
    let mut out = String::new();
    let (n, m) = (c.qubits.len(), c.bits.len());
    let _ = writeln!(out, "OPENQASM 3.0;");
    let _ = writeln!(out, "include \"stdgates.inc\";");
    let _ = writeln!(
        out,
        "// Translation by qf-hdl {} from `{}`.",
        env!("CARGO_PKG_VERSION"),
        c.name
    );
    for (i, q) in c.qubits.iter().enumerate() {
        let mut line = format!("// q[{i}] = {}", q.name);
        if let Some(p) = &q.port {
            let _ = write!(line, " (@port {p})");
        }
        if q.input {
            line.push_str(" [caller-provided]");
            report.loss(
                None,
                format!("`{}` is provided by the caller in QF-HDL; in OpenQASM it is the program qubit q[{i}] and starts in the implementation's initial state", q.name),
            );
        }
        let _ = writeln!(out, "{line}");
    }
    if n > 0 {
        let _ = writeln!(out, "qubit[{n}] q;");
    }
    if m > 0 {
        let names: Vec<String> = c
            .bits
            .iter()
            .enumerate()
            .map(|(i, b)| format!("c[{i}] = {b}"))
            .collect();
        let _ = writeln!(out, "bit[{m}] c; // {}", names.join(", "));
    }
    if opts.reset_allocated && n > 0 {
        let _ = writeln!(out, "reset q;");
    } else if c.qubits.iter().any(|q| !q.input) {
        report.info(None, "QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)");
    }

    let mut body = String::new();
    write_ops(&c.ops, 0, &mut body, &mut report)?;
    out.push_str(&body);

    match &c.output {
        Output::Bits(bits) => {
            let identity =
                bits.iter().enumerate().all(|(i, b)| *b as usize == i) && bits.len() == m;
            if opts.declare_outputs {
                let _ = writeln!(out, "output bit[{}] result;", bits.len());
                for (i, b) in bits.iter().enumerate() {
                    let _ = writeln!(out, "result[{i}] = c[{b}];");
                }
            } else if !identity {
                let order: Vec<String> = bits.iter().map(|b| format!("c[{b}]")).collect();
                let _ = writeln!(out, "// QF-HDL result order: [{}]", order.join(", "));
                report.info(None, format!("the QF-HDL result is [{}]", order.join(", ")));
            }
        }
        Output::Qubits(qs) => {
            let list: Vec<String> = qs.iter().map(|q| format!("q[{q}]")).collect();
            let _ = writeln!(out, "// QF-HDL returns the qubit(s) [{}]", list.join(", "));
            report.loss(None, format!("OpenQASM has no quantum return values; the returned qubit(s) [{}] are only named in a comment", list.join(", ")));
        }
        Output::None => {}
    }
    Ok(Translation { text: out, report })
}

fn write_ops(
    ops: &[Op],
    depth: usize,
    out: &mut String,
    report: &mut Report,
) -> Result<(), InteropError> {
    let pad = "    ".repeat(depth);
    for op in ops {
        match &op.kind {
            OpKind::Gate {
                gate,
                params,
                qubits,
            } => {
                let args: Vec<String> = qubits.iter().map(|q| format!("q[{q}]")).collect();
                let ps = if params.is_empty() {
                    String::new()
                } else {
                    format!(
                        "({})",
                        params
                            .iter()
                            .map(|p| format_angle(*p))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                let _ = writeln!(out, "{pad}{}{ps} {};", gate.name(), args.join(", "));
            }
            OpKind::Measure { qubit, bit } => {
                let _ = writeln!(out, "{pad}c[{bit}] = measure q[{qubit}];");
            }
            OpKind::Reset { qubit } => {
                let _ = writeln!(out, "{pad}reset q[{qubit}];");
            }
            OpKind::Discard { qubit } => {
                let _ = writeln!(out, "{pad}// discard q[{qubit}]");
                report.info(None, "`discard` has no OpenQASM statement; the qubit is left idle and never read again");
            }
            OpKind::Configure { a, b, on } => {
                let _ = writeln!(
                    out,
                    "{pad}// configure coupler {a}<->{b} {}",
                    if *on { "on" } else { "off" }
                );
                report.loss(
                    None,
                    "coupler reconfiguration has no OpenQASM 3 statement; it is kept as a comment",
                );
            }
            OpKind::If {
                cond,
                then_ops,
                else_ops,
            } => {
                let c = condition(cond).map_err(|why| {
                    InteropError::general(format!(
                        "condition `{}` cannot be expressed portably: {why}",
                        cond.render(&[])
                    ))
                    .hint("OpenQASM conditions here compare bits or whole registers with integers")
                })?;
                let _ = writeln!(out, "{pad}if ({c}) {{");
                write_ops(then_ops, depth + 1, out, report)?;
                if else_ops.is_empty() {
                    let _ = writeln!(out, "{pad}}}");
                } else {
                    let _ = writeln!(out, "{pad}}} else {{");
                    write_ops(else_ops, depth + 1, out, report)?;
                    let _ = writeln!(out, "{pad}}}");
                }
            }
        }
    }
    Ok(())
}

/// A classical value usable in comparisons.
fn value(e: &CExpr) -> Result<String, String> {
    match e {
        CExpr::Int { v } => Ok(v.to_string()),
        CExpr::Bool { v } => Ok(i64::from(*v).to_string()),
        CExpr::Bit { bit } => Ok(format!("c[{bit}]")),
        CExpr::Reg { .. } => {
            Err("registers of arbitrary bits can only be compared with integers".into())
        }
        _ => Err("arithmetic on measurement results".into()),
    }
}

/// A boolean condition.
fn condition(e: &CExpr) -> Result<String, String> {
    match e {
        CExpr::Bool { v } => Ok(v.to_string()),
        CExpr::Int { v } => Ok((*v != 0).to_string()),
        CExpr::Bit { bit } => Ok(format!("c[{bit}] == 1")),
        CExpr::Unary { op: UnOp::Not, e } => Ok(format!("!({})", condition(e)?)),
        CExpr::Binary {
            op: op @ (BinOp::And | BinOp::Or),
            a,
            b,
        } => Ok(format!(
            "({}) {} ({})",
            condition(a)?,
            op.symbol(),
            condition(b)?
        )),
        CExpr::Binary {
            op: op @ (BinOp::Eq | BinOp::Ne),
            a,
            b,
        } => {
            let reg_vs_int = match (a.as_ref(), b.as_ref()) {
                (CExpr::Reg { bits }, CExpr::Int { v })
                | (CExpr::Int { v }, CExpr::Reg { bits }) => Some((bits, *v)),
                _ => None,
            };
            if let Some((bits, v)) = reg_vs_int {
                // Little-endian register value, compared bit by bit.
                let fits = v >= 0 && (bits.len() >= 63 || v < (1i64 << bits.len()));
                let eq = if fits {
                    bits.iter()
                        .enumerate()
                        .map(|(i, b)| format!("c[{b}] == {}", (v >> i) & 1))
                        .collect::<Vec<_>>()
                        .join(" && ")
                } else {
                    "false".to_owned()
                };
                return Ok(if *op == BinOp::Eq {
                    eq
                } else {
                    format!("!({eq})")
                });
            }
            Ok(format!("{} {} {}", value(a)?, op.symbol(), value(b)?))
        }
        CExpr::Binary { op, a, b }
            if matches!(op, BinOp::Le | BinOp::Ge | BinOp::Lt | BinOp::Gt) =>
        {
            Ok(format!("{} {} {}", value(a)?, op.symbol(), value(b)?))
        }
        _ => Err("not a comparison of bits".into()),
    }
}
