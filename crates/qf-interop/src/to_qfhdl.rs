//! Imported OpenQASM → QF-HDL source.
//!
//! The result is ordinary, idiomatic QF-HDL: registers become `qubit`
//! declarations, every measurement becomes an immutable `let` binding (a bit
//! measured twice gets a fresh name the second time, so later conditions read
//! the right value), and every qubit is closed with `discard` before `return`.
//! The text is meant to be checked by the QF-HDL front end like any other
//! source; the test suite does exactly that.

use std::collections::HashSet;
use std::fmt::Write;

use qf_ir::{BinOp, CExpr, GateKind, Op, OpKind, UnOp};
use qf_syntax::lexer::Kw;

use crate::angle::format_angle;
use crate::import::{Imported, Register};
use crate::{InteropError, Report, Translation};

/// Translate an imported program to QF-HDL source.
pub fn to_qfhdl_source(imp: &Imported) -> Result<Translation, InteropError> {
    let mut w = Writer {
        names: Names::default(),
        qubit_ref: Vec::new(),
        bit_name: vec![None; imp.circuit.bits.len()],
        bit_label: imp
            .circuit
            .bits
            .iter()
            .map(|b| b.replace(['[', ']'], ""))
            .collect(),
        report: imp.report.clone(),
        out: String::new(),
    };
    let module = w.names.fresh(&imp.circuit.name, true);
    // Qubit names, register by register.
    let mut qdecls = Vec::new();
    w.qubit_ref = vec![String::new(); imp.circuit.qubits.len()];
    for r in imp.registers.iter().filter(|r| r.quantum) {
        let name = w.names.fresh(&r.name, false);
        for i in 0..r.size {
            w.qubit_ref[(r.offset + i) as usize] = if r.array {
                format!("{name}[{i}]")
            } else {
                name.clone()
            };
        }
        qdecls.push(if r.array {
            format!("{name}[{}]", r.size)
        } else {
            name
        });
    }
    let outputs: Vec<&Register> = imp.registers.iter().filter(|r| !r.quantum).collect();
    let nout: u32 = outputs.iter().map(|r| r.size).sum();

    let _ = writeln!(w.out, "qfhdl 0.1;");
    let _ = writeln!(
        w.out,
        "// Imported from OpenQASM {} by qf-hdl {}.",
        imp.version,
        env!("CARGO_PKG_VERSION")
    );
    let ret = if nout == 0 {
        String::new()
    } else if nout == 1 {
        " -> bit".into()
    } else {
        format!(" -> bit[{nout}]")
    };
    let _ = writeln!(w.out, "module {module}(){ret} {{");
    if !qdecls.is_empty() {
        let _ = writeln!(w.out, "    qubit {};", qdecls.join(", "));
    }
    let (body, discards): (Vec<&Op>, Vec<&Op>) = imp
        .circuit
        .ops
        .iter()
        .partition(|op| !matches!(op.kind, OpKind::Discard { .. }));
    for op in body {
        w.op(op, 1, true)?;
    }
    // Close registers as wholes when every element is discarded at the end.
    let discarded: HashSet<u32> = discards
        .iter()
        .filter_map(|op| {
            if let OpKind::Discard { qubit } = op.kind {
                Some(qubit)
            } else {
                None
            }
        })
        .collect();
    for r in imp.registers.iter().filter(|r| r.quantum) {
        if (r.offset..r.offset + r.size).all(|q| discarded.contains(&q)) {
            let first = &w.qubit_ref[r.offset as usize];
            let name = first.split('[').next().unwrap_or(first).to_owned();
            let _ = writeln!(w.out, "    discard {name};");
        }
    }
    if nout > 0 {
        let mut items = Vec::new();
        for r in &outputs {
            for b in r.offset..r.offset + r.size {
                match &w.bit_name[b as usize] {
                    Some(n) => items.push(n.clone()),
                    None => {
                        return Err(InteropError::general(format!("bit `{}` is never measured", imp.circuit.bits[b as usize]))
                            .hint("QF-HDL results are measurement outcomes; an unwritten bit has no QF-HDL equivalent"));
                    }
                }
            }
        }
        let value = if items.len() == 1 {
            items.remove(0)
        } else {
            format!("[{}]", items.join(", "))
        };
        let _ = writeln!(w.out, "    return {value};");
    }
    w.out.push_str("}\n");
    Ok(Translation {
        text: w.out,
        report: w.report,
    })
}

#[derive(Default)]
struct Names {
    used: HashSet<String>,
}

impl Names {
    /// A valid, unused QF-HDL identifier derived from `base`.
    fn fresh(&mut self, base: &str, module: bool) -> String {
        let mut s: String = base
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        s = s.trim_matches('_').to_owned();
        if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) {
            s.insert(0, if module { 'M' } else { 'v' });
        }
        if Kw::from_text(&s).is_some() {
            s.push('_');
        }
        let mut candidate = s.clone();
        let mut k = 1;
        while !self.used.insert(candidate.clone()) {
            candidate = format!("{s}_{k}");
            k += 1;
        }
        candidate
    }
}

struct Writer {
    names: Names,
    qubit_ref: Vec<String>,
    /// Current QF-HDL binding of each OpenQASM bit.
    bit_name: Vec<Option<String>>,
    /// Base name for bindings of each bit (`c[0]` → `c0`).
    bit_label: Vec<String>,
    report: Report,
    out: String,
}

impl Writer {
    fn op(&mut self, op: &Op, depth: usize, top: bool) -> Result<(), InteropError> {
        let pad = "    ".repeat(depth);
        match &op.kind {
            OpKind::Gate {
                gate,
                params,
                qubits,
            } => {
                let (name, params) = match gate {
                    GateKind::Sdg => ("rz", vec![-std::f64::consts::FRAC_PI_2]),
                    GateKind::Tdg => ("rz", vec![-std::f64::consts::FRAC_PI_4]),
                    g => (g.name(), params.clone()),
                };
                if matches!(gate, GateKind::Sdg | GateKind::Tdg) {
                    self.report.info(
                        None,
                        format!(
                            "`{}` written as `rz` (identical up to global phase)",
                            gate.name()
                        ),
                    );
                }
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
                let args: Vec<&str> = qubits
                    .iter()
                    .map(|q| self.qubit_ref[*q as usize].as_str())
                    .collect();
                let _ = writeln!(self.out, "{pad}{name}{ps} {};", args.join(", "));
            }
            OpKind::Measure { qubit, bit } => {
                if !top {
                    return Err(InteropError::general("a measurement inside `if` cannot be expressed in the QF-HDL core")
                        .hint("measurement results are immutable `let` bindings scoped to their block; measure before the `if`"));
                }
                let name = self.names.fresh(&self.bit_label[*bit as usize], false);
                let _ = writeln!(
                    self.out,
                    "{pad}let {name} = measure {};",
                    self.qubit_ref[*qubit as usize]
                );
                self.bit_name[*bit as usize] = Some(name);
            }
            OpKind::Reset { qubit } => {
                let _ = writeln!(self.out, "{pad}reset {};", self.qubit_ref[*qubit as usize]);
            }
            OpKind::Discard { .. } => {}
            OpKind::Configure { .. } => {
                return Err(InteropError::general(
                    "coupler reconfiguration belongs to a fabric, not to a QF-HDL module",
                ));
            }
            OpKind::If {
                cond,
                then_ops,
                else_ops,
            } => {
                let c = self.cond(cond)?;
                let _ = writeln!(self.out, "{pad}if {c} {{");
                for o in then_ops {
                    self.op(o, depth + 1, false)?;
                }
                if else_ops.is_empty() {
                    let _ = writeln!(self.out, "{pad}}}");
                } else {
                    let _ = writeln!(self.out, "{pad}}} else {{");
                    for o in else_ops {
                        self.op(o, depth + 1, false)?;
                    }
                    let _ = writeln!(self.out, "{pad}}}");
                }
            }
        }
        Ok(())
    }

    fn bit(&self, bit: u32) -> Result<String, InteropError> {
        self.bit_name[bit as usize].clone().ok_or_else(|| {
            InteropError::general("a condition reads a bit before any measurement writes it")
                .hint("OpenQASM initializes bits to 0 implicitly; QF-HDL conditions read measurement results only")
        })
    }

    fn cond(&self, e: &CExpr) -> Result<String, InteropError> {
        Ok(match e {
            CExpr::Bool { v } => v.to_string(),
            CExpr::Int { v } => v.to_string(),
            CExpr::Bit { bit } => format!("{} == 1", self.bit(*bit)?),
            CExpr::Unary { op: UnOp::Not, e } => format!("!({})", self.cond(e)?),
            CExpr::Binary { op, a, b } => {
                if let (CExpr::Reg { bits }, CExpr::Int { v })
                | (CExpr::Int { v }, CExpr::Reg { bits }) = (a.as_ref(), b.as_ref())
                {
                    if matches!(op, BinOp::Eq | BinOp::Ne) {
                        let fits = *v >= 0 && (bits.len() >= 63 || *v < (1i64 << bits.len()));
                        let eq = if fits {
                            let terms = bits
                                .iter()
                                .enumerate()
                                .map(|(i, b)| Ok(format!("{} == {}", self.bit(*b)?, (v >> i) & 1)))
                                .collect::<Result<Vec<_>, InteropError>>()?;
                            terms.join(" && ")
                        } else {
                            "false".into()
                        };
                        return Ok(if *op == BinOp::Eq {
                            eq
                        } else {
                            format!("!({eq})")
                        });
                    }
                }
                let side = |x: &CExpr| -> Result<String, InteropError> {
                    match x {
                        CExpr::Bit { bit } => self.bit(*bit),
                        CExpr::Int { v } => Ok(v.to_string()),
                        CExpr::Bool { v } => Ok(v.to_string()),
                        other => Ok(format!("({})", self.cond(other)?)),
                    }
                };
                match op {
                    BinOp::And | BinOp::Or => {
                        format!("({}) {} ({})", self.cond(a)?, op.symbol(), self.cond(b)?)
                    }
                    _ => format!("{} {} {}", side(a)?, op.symbol(), side(b)?),
                }
            }
            CExpr::Reg { .. } | CExpr::Unary { .. } => {
                return Err(
                    InteropError::general("this condition has no QF-HDL core equivalent")
                        .hint("compare bits with 0 or 1"),
                );
            }
        })
    }
}
