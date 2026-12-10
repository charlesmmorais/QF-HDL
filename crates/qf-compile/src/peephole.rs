//! Exact local simplification: cancel adjacent inverse gates and merge
//! adjacent rotations about the same axis.
//!
//! Two gates are *adjacent* when no operation between them touches any of
//! their qubits. Every rewrite is an identity up to global phase. Blocks of an
//! `if` are simplified independently; the `if` itself is a barrier.

use std::collections::HashMap;
use std::f64::consts::TAU;

use qf_ir::{GateKind, Op, OpKind};

const ANGLE_EPS: f64 = 1e-12;

/// `θ ≡ 0 (mod 2π)`: the rotation is the identity up to global phase.
fn is_trivial_angle(theta: f64) -> bool {
    let r = theta.rem_euclid(TAU);
    r < ANGLE_EPS || TAU - r < ANGLE_EPS
}

enum Rewrite {
    Cancel,
    Merge(f64),
}

fn rewrite(prev: &OpKind, next: &OpKind) -> Option<Rewrite> {
    use GateKind::*;
    let (
        OpKind::Gate {
            gate: g1,
            params: p1,
            qubits: q1,
        },
        OpKind::Gate {
            gate: g2,
            params: p2,
            qubits: q2,
        },
    ) = (prev, next)
    else {
        return None;
    };
    let same_order = q1 == q2;
    let same_set = same_order || (q1.len() == 2 && q1[0] == q2[1] && q1[1] == q2[0]);
    match (g1, g2) {
        (Rx, Rx) | (Ry, Ry) | (Rz, Rz) if same_order => Some(Rewrite::Merge(p1[0] + p2[0])),
        (H, H) | (X, X) | (Y, Y) | (Z, Z) | (Cx, Cx) if same_order => Some(Rewrite::Cancel),
        (Cz, Cz) | (Swap, Swap) if same_set => Some(Rewrite::Cancel),
        (S, Sdg) | (Sdg, S) | (T, Tdg) | (Tdg, T) if same_order => Some(Rewrite::Cancel),
        _ => None,
    }
}

fn touched(op: &Op, out: &mut Vec<u32>) {
    match &op.kind {
        OpKind::If {
            then_ops, else_ops, ..
        } => {
            for o in then_ops.iter().chain(else_ops) {
                touched(o, out);
            }
        }
        k => out.extend(k.qubits()),
    }
}

/// Simplify a block of operations.
pub fn simplify(ops: Vec<Op>) -> Vec<Op> {
    let mut out: Vec<Option<Op>> = Vec::with_capacity(ops.len());
    // For each qubit, the stack of indices in `out` of live ops touching it.
    let mut stacks: HashMap<u32, Vec<usize>> = HashMap::new();

    for op in ops {
        let op = match op.kind {
            OpKind::If {
                cond,
                then_ops,
                else_ops,
            } => Op {
                kind: OpKind::If {
                    cond,
                    then_ops: simplify(then_ops),
                    else_ops: simplify(else_ops),
                },
                ..op
            },
            OpKind::Gate {
                gate: GateKind::Rx | GateKind::Ry | GateKind::Rz,
                ref params,
                ..
            } if is_trivial_angle(params[0]) => {
                continue;
            }
            _ => op,
        };
        let mut qs = Vec::new();
        touched(&op, &mut qs);
        qs.sort_unstable();
        qs.dedup();

        // The previous op, if it is the latest op on every one of our qubits
        // and touches exactly the same qubits.
        let prev = qs
            .first()
            .and_then(|q| stacks.get(q).and_then(|s| s.last()).copied())
            .filter(|j| {
                qs.iter()
                    .all(|q| stacks.get(q).and_then(|s| s.last()) == Some(j))
            })
            .filter(|j| {
                let mut pq = Vec::new();
                touched(out[*j].as_ref().expect("live"), &mut pq);
                pq.sort_unstable();
                pq.dedup();
                pq == qs
            });

        if let Some(j) = prev {
            let prev_kind = &out[j].as_ref().expect("live").kind;
            match rewrite(prev_kind, &op.kind) {
                Some(Rewrite::Cancel) => {
                    out[j] = None;
                    for q in &qs {
                        stacks.get_mut(q).expect("present").pop();
                    }
                    continue;
                }
                Some(Rewrite::Merge(theta)) => {
                    if is_trivial_angle(theta) {
                        out[j] = None;
                        for q in &qs {
                            stacks.get_mut(q).expect("present").pop();
                        }
                    } else if let Some(Op {
                        kind: OpKind::Gate { params, .. },
                        ..
                    }) = out[j].as_mut()
                    {
                        params[0] = theta;
                    }
                    continue;
                }
                None => {}
            }
        }
        let idx = out.len();
        out.push(Some(op));
        for q in qs {
            stacks.entry(q).or_default().push(idx);
        }
    }
    out.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(gate: GateKind, qs: &[u32]) -> Op {
        Op::gate(gate, qs.to_vec())
    }

    #[test]
    fn nested_cancellation() {
        let ops = vec![
            g(GateKind::H, &[0]),
            g(GateKind::X, &[0]),
            g(GateKind::X, &[0]),
            g(GateKind::H, &[0]),
        ];
        assert!(simplify(ops).is_empty());
    }

    #[test]
    fn intervening_ops_block_cancellation() {
        let ops = vec![
            g(GateKind::Cx, &[0, 1]),
            g(GateKind::Cx, &[1, 2]),
            g(GateKind::Cx, &[0, 1]),
        ];
        assert_eq!(simplify(ops.clone()), ops);
        let ops = vec![
            g(GateKind::Cx, &[0, 1]),
            g(GateKind::H, &[2]),
            g(GateKind::Cx, &[0, 1]),
        ];
        assert_eq!(simplify(ops), vec![g(GateKind::H, &[2])]);
    }

    #[test]
    fn direction_matters_for_cx_but_not_cz() {
        let cx = vec![g(GateKind::Cx, &[0, 1]), g(GateKind::Cx, &[1, 0])];
        assert_eq!(simplify(cx.clone()).len(), 2);
        let cz = vec![g(GateKind::Cz, &[0, 1]), g(GateKind::Cz, &[1, 0])];
        assert!(simplify(cz).is_empty());
    }

    #[test]
    fn rotations_merge_and_vanish() {
        let ops = vec![
            Op::gate_p(GateKind::Rz, vec![0.3], vec![0]),
            Op::gate_p(GateKind::Rz, vec![0.4], vec![0]),
        ];
        let out = simplify(ops);
        assert_eq!(out.len(), 1);
        let OpKind::Gate { params, .. } = &out[0].kind else {
            panic!()
        };
        assert!((params[0] - 0.7).abs() < 1e-15);
        let ops = vec![
            Op::gate_p(GateKind::Rx, vec![std::f64::consts::PI], vec![0]),
            Op::gate_p(GateKind::Rx, vec![std::f64::consts::PI], vec![0]),
        ];
        assert!(simplify(ops).is_empty());
    }

    #[test]
    fn measurement_is_a_barrier() {
        let ops = vec![
            g(GateKind::X, &[0]),
            Op::new(OpKind::Measure { qubit: 0, bit: 0 }),
            g(GateKind::X, &[0]),
        ];
        assert_eq!(simplify(ops.clone()), ops);
    }
}
