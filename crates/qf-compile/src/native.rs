//! Realization of gates in the fabric's native set.
//!
//! Each rule is an identity up to global phase (verified against the
//! simulator in the test suite). Realization searches the rules recursively
//! with a depth bound and keeps the cheapest result (fewest two-qubit gates,
//! then fewest gates). A `reset` that is not native is emulated by measurement
//! and a classically controlled X when the fabric allows it.

use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use qf_fabric::{Fabric, MEASURE, RESET};
use qf_ir::{CExpr, Circuit, GateKind, Op, OpKind, Origin, SrcSpan};

/// One gate of a decomposition, with operands as indices into the original operands.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub gate: GateKind,
    pub params: Vec<f64>,
    pub operands: Vec<usize>,
}

fn st(gate: GateKind, params: &[f64], operands: &[usize]) -> Step {
    Step {
        gate,
        params: params.to_vec(),
        operands: operands.to_vec(),
    }
}

const ANGLE_EPS: f64 = 1e-12;

/// `θ = k·π/4` for an integer `k` (mod 8), if so.
fn eighth_turns(theta: f64) -> Option<u8> {
    let k = theta / FRAC_PI_4;
    let r = k.round();
    ((k - r).abs() < ANGLE_EPS).then(|| r.rem_euclid(8.0) as u8)
}

/// Rewrite rules for `g(params)`, each an identity up to global phase.
pub fn rules(g: GateKind, p: &[f64]) -> Vec<Vec<Step>> {
    use GateKind::*;
    let q = [0usize];
    let theta = p.first().copied().unwrap_or(0.0);
    match g {
        H => vec![
            vec![st(Ry, &[FRAC_PI_2], &q), st(X, &[], &q)],
            vec![
                st(Rz, &[FRAC_PI_2], &q),
                st(Rx, &[FRAC_PI_2], &q),
                st(Rz, &[FRAC_PI_2], &q),
            ],
        ],
        X => vec![
            vec![st(Rx, &[PI], &q)],
            vec![st(H, &[], &q), st(Z, &[], &q), st(H, &[], &q)],
            vec![st(Z, &[], &q), st(Y, &[], &q)],
        ],
        Y => vec![
            vec![st(Ry, &[PI], &q)],
            vec![st(Z, &[], &q), st(X, &[], &q)],
        ],
        Z => vec![
            vec![st(Rz, &[PI], &q)],
            vec![st(S, &[], &q), st(S, &[], &q)],
            vec![st(H, &[], &q), st(X, &[], &q), st(H, &[], &q)],
        ],
        S => vec![
            vec![st(Rz, &[FRAC_PI_2], &q)],
            vec![st(T, &[], &q), st(T, &[], &q)],
        ],
        Sdg => vec![
            vec![st(Rz, &[-FRAC_PI_2], &q)],
            vec![st(Z, &[], &q), st(S, &[], &q)],
        ],
        T => vec![vec![st(Rz, &[FRAC_PI_4], &q)]],
        // T⁷ = Z·S·T.
        Tdg => vec![
            vec![st(Rz, &[-FRAC_PI_4], &q)],
            vec![st(Z, &[], &q), st(S, &[], &q), st(T, &[], &q)],
        ],
        Rx => vec![
            vec![st(H, &[], &q), st(Rz, &[theta], &q), st(H, &[], &q)],
            vec![
                st(Rz, &[FRAC_PI_2], &q),
                st(Ry, &[theta], &q),
                st(Rz, &[-FRAC_PI_2], &q),
            ],
        ],
        Ry => vec![
            vec![
                st(Rz, &[-FRAC_PI_2], &q),
                st(Rx, &[theta], &q),
                st(Rz, &[FRAC_PI_2], &q),
            ],
            vec![st(Sdg, &[], &q), st(Rx, &[theta], &q), st(S, &[], &q)],
        ],
        Rz => {
            let mut v = Vec::new();
            if let Some(k) = eighth_turns(theta) {
                v.push(match k {
                    0 => vec![],
                    1 => vec![st(T, &[], &q)],
                    2 => vec![st(S, &[], &q)],
                    3 => vec![st(S, &[], &q), st(T, &[], &q)],
                    4 => vec![st(Z, &[], &q)],
                    5 => vec![st(Z, &[], &q), st(T, &[], &q)],
                    6 => vec![st(Sdg, &[], &q)],
                    _ => vec![st(Tdg, &[], &q)],
                });
            }
            v.push(vec![st(H, &[], &q), st(Rx, &[theta], &q), st(H, &[], &q)]);
            v.push(vec![
                st(Rx, &[-FRAC_PI_2], &q),
                st(Ry, &[theta], &q),
                st(Rx, &[FRAC_PI_2], &q),
            ]);
            v
        }
        Cx => vec![vec![
            st(H, &[], &[1]),
            st(Cz, &[], &[0, 1]),
            st(H, &[], &[1]),
        ]],
        Cz => vec![vec![
            st(H, &[], &[1]),
            st(Cx, &[], &[0, 1]),
            st(H, &[], &[1]),
        ]],
        Swap => vec![vec![
            st(Cx, &[], &[0, 1]),
            st(Cx, &[], &[1, 0]),
            st(Cx, &[], &[0, 1]),
        ]],
    }
}

const MAX_DEPTH: u32 = 4;

fn cost(seq: &[Step]) -> (usize, usize) {
    (
        seq.iter().filter(|s| s.gate.is_two_qubit()).count(),
        seq.len(),
    )
}

/// Memoizing realizer for one fabric.
pub struct Realizer<'f> {
    fabric: &'f Fabric,
    memo: HashMap<(GateKind, Vec<u64>, u32), Option<Vec<Step>>>,
}

impl<'f> Realizer<'f> {
    pub fn new(fabric: &'f Fabric) -> Self {
        Realizer {
            fabric,
            memo: HashMap::new(),
        }
    }

    /// Cheapest native realization of `g(params)` on operands `0..arity`.
    pub fn realize(&mut self, g: GateKind, params: &[f64]) -> Option<Vec<Step>> {
        self.go(g, params, MAX_DEPTH)
    }

    fn go(&mut self, g: GateKind, params: &[f64], depth: u32) -> Option<Vec<Step>> {
        let operands: Vec<usize> = (0..g.arity()).collect();
        if self.fabric.supports_gate(g) {
            return Some(vec![st(g, params, &operands)]);
        }
        // The depth strictly decreases, so rule cycles (H → Rx → H …) terminate.
        if depth == 0 {
            return None;
        }
        let key = (g, params.iter().map(|p| p.to_bits()).collect(), depth);
        if let Some(r) = self.memo.get(&key) {
            return r.clone();
        }
        let mut best: Option<Vec<Step>> = None;
        for rule in rules(g, params) {
            let mut seq = Vec::new();
            let mut ok = true;
            for step in &rule {
                match self.go(step.gate, &step.params, depth - 1) {
                    Some(sub) => seq.extend(sub.into_iter().map(|s| Step {
                        operands: s.operands.iter().map(|i| step.operands[*i]).collect(),
                        ..s
                    })),
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && best.as_ref().is_none_or(|b| cost(&seq) < cost(b)) {
                best = Some(seq);
            }
        }
        self.memo.insert(key, best.clone());
        best
    }
}

/// Why an operation cannot be realized.
#[derive(Debug, Clone, PartialEq)]
pub struct Unrealizable {
    pub what: String,
    /// Source span of the operation, when known.
    pub span: Option<SrcSpan>,
}

/// Rewrite every operation of a physical circuit into native operations.
pub fn to_native(circuit: &mut Circuit, fabric: &Fabric) -> Result<(), Unrealizable> {
    let mut r = Realizer::new(fabric);
    let ops = std::mem::take(&mut circuit.ops);
    circuit.ops = lower_ops(ops, &mut r, fabric, &mut circuit.bits)?;
    Ok(())
}

fn lower_ops(
    ops: Vec<Op>,
    r: &mut Realizer<'_>,
    fabric: &Fabric,
    bits: &mut Vec<String>,
) -> Result<Vec<Op>, Unrealizable> {
    let mut out = Vec::with_capacity(ops.len());
    for op in ops {
        let meta = |kind: OpKind, from: &str| Op {
            kind,
            span: op.span,
            origin: match &op.origin {
                Origin::Source => Origin::Decomposed {
                    from: from.to_owned(),
                },
                other => other.clone(),
            },
            logical: op.logical,
        };
        match &op.kind {
            OpKind::Gate {
                gate,
                params,
                qubits,
            } => {
                if fabric.supports_gate(*gate) {
                    out.push(op);
                    continue;
                }
                let Some(seq) = r.realize(*gate, params) else {
                    return Err(Unrealizable {
                        what: format!(
                            "gate `{}` has no realization in the native set",
                            gate.name()
                        ),
                        span: op.span,
                    });
                };
                for s in seq {
                    out.push(meta(
                        OpKind::Gate {
                            gate: s.gate,
                            params: s.params,
                            qubits: s.operands.iter().map(|i| qubits[*i]).collect(),
                        },
                        gate.name(),
                    ));
                }
            }
            OpKind::Measure { .. } if !fabric.supports(MEASURE) => {
                return Err(Unrealizable {
                    what: "the fabric does not offer `measure`".into(),
                    span: op.span,
                });
            }
            OpKind::Reset { qubit } if !fabric.supports(RESET) => {
                let q = *qubit;
                let x = r.realize(GateKind::X, &[]);
                let (true, Some(x)) = (fabric.supports(MEASURE), x) else {
                    return Err(Unrealizable {
                        what:
                            "the fabric offers neither `reset` nor measurement with X to emulate it"
                                .into(),
                        span: op.span,
                    });
                };
                bits.push(format!("reset#{}", bits.len()));
                let bit = (bits.len() - 1) as u32;
                let then_ops = x
                    .into_iter()
                    .map(|s| {
                        meta(
                            OpKind::Gate {
                                gate: s.gate,
                                params: s.params,
                                qubits: vec![q],
                            },
                            "reset",
                        )
                    })
                    .collect();
                out.push(meta(OpKind::Measure { qubit: q, bit }, "reset"));
                out.push(meta(
                    OpKind::If {
                        cond: CExpr::Bit { bit },
                        then_ops,
                        else_ops: vec![],
                    },
                    "reset",
                ));
            }
            OpKind::If { .. } => {
                let Op {
                    kind:
                        OpKind::If {
                            cond,
                            then_ops,
                            else_ops,
                        },
                    span,
                    origin,
                    logical,
                } = op
                else {
                    unreachable!("matched above")
                };
                out.push(Op {
                    kind: OpKind::If {
                        cond,
                        then_ops: lower_ops(then_ops, r, fabric, bits)?,
                        else_ops: lower_ops(else_ops, r, fabric, bits)?,
                    },
                    span,
                    origin,
                    logical,
                });
            }
            _ => out.push(op),
        }
    }
    Ok(out)
}
