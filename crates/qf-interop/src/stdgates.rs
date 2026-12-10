//! OpenQASM standard gates (`stdgates.inc`, `qelib1.inc`, and the OpenQASM 2
//! built-ins `U`/`CX`) expressed in QF-HDL core gates, exactly up to global
//! phase. Every rule is checked against the simulator in the test suite.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use qf_ir::GateKind::{self, *};

/// A gate application on operand indices.
pub type Step = (GateKind, Vec<f64>, Vec<usize>);

fn g(k: GateKind, p: &[f64], q: &[usize]) -> Step {
    (k, p.to_vec(), q.to_vec())
}

/// Arity and parameter count of a standard gate.
pub fn signature(name: &str) -> Option<(usize, usize)> {
    Some(match name {
        "id" | "i" | "h" | "x" | "y" | "z" | "s" | "sdg" | "t" | "tdg" | "sx" | "sxdg" => (1, 0),
        "rx" | "ry" | "rz" | "p" | "u1" | "phase" => (1, 1),
        "u2" => (1, 2),
        "u" | "U" | "u3" => (1, 3),
        "cx" | "CX" | "cnot" | "cz" | "cy" | "ch" | "swap" => (2, 0),
        "crx" | "cry" | "crz" | "cp" | "cu1" | "cphase" | "rzz" => (2, 1),
        "ccx" | "toffoli" | "cswap" | "fredkin" => (3, 0),
        _ => return None,
    })
}

/// Whether the realization of `name` is exact only up to a global phase.
pub fn up_to_phase(name: &str) -> bool {
    matches!(
        name,
        "p" | "u1" | "phase" | "u2" | "u" | "U" | "u3" | "sx" | "sxdg" | "cp" | "cu1" | "cphase"
    )
}

/// Realization of a standard gate, or `None` if unknown.
pub fn realize(name: &str, p: &[f64]) -> Option<Vec<Step>> {
    let t = p.first().copied().unwrap_or(0.0);
    Some(match name {
        "id" | "i" => vec![],
        "h" => vec![g(H, &[], &[0])],
        "x" => vec![g(X, &[], &[0])],
        "y" => vec![g(Y, &[], &[0])],
        "z" => vec![g(Z, &[], &[0])],
        "s" => vec![g(S, &[], &[0])],
        "sdg" => vec![g(Sdg, &[], &[0])],
        "t" => vec![g(T, &[], &[0])],
        "tdg" => vec![g(Tdg, &[], &[0])],
        "sx" => vec![g(Rx, &[FRAC_PI_2], &[0])],
        "sxdg" => vec![g(Rx, &[-FRAC_PI_2], &[0])],
        "rx" => vec![g(Rx, &[t], &[0])],
        "ry" => vec![g(Ry, &[t], &[0])],
        "rz" | "p" | "u1" | "phase" => vec![g(Rz, &[t], &[0])],
        // U(θ, φ, λ) = Rz(φ)·Ry(θ)·Rz(λ) up to global phase.
        "u" | "U" | "u3" => vec![
            g(Rz, &[p[2]], &[0]),
            g(Ry, &[p[0]], &[0]),
            g(Rz, &[p[1]], &[0]),
        ],
        "u2" => vec![
            g(Rz, &[p[1]], &[0]),
            g(Ry, &[FRAC_PI_2], &[0]),
            g(Rz, &[p[0]], &[0]),
        ],
        "cx" | "CX" | "cnot" => vec![g(Cx, &[], &[0, 1])],
        "cz" => vec![g(Cz, &[], &[0, 1])],
        "swap" => vec![g(Swap, &[], &[0, 1])],
        "cy" => vec![g(Sdg, &[], &[1]), g(Cx, &[], &[0, 1]), g(S, &[], &[1])],
        // CH = (I⊗Ry(π/4))·CZ·(I⊗Ry(−π/4)).
        "ch" => vec![
            g(Ry, &[-FRAC_PI_4], &[1]),
            g(Cz, &[], &[0, 1]),
            g(Ry, &[FRAC_PI_4], &[1]),
        ],
        "crz" => vec![
            g(Rz, &[t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
            g(Rz, &[-t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
        ],
        "cry" => vec![
            g(Ry, &[t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
            g(Ry, &[-t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
        ],
        "crx" => vec![
            g(H, &[], &[1]),
            g(Rz, &[t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
            g(Rz, &[-t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
            g(H, &[], &[1]),
        ],
        "cp" | "cu1" | "cphase" => vec![
            g(Rz, &[t / 2.0], &[0]),
            g(Rz, &[t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
            g(Rz, &[-t / 2.0], &[1]),
            g(Cx, &[], &[0, 1]),
        ],
        "rzz" => vec![g(Cx, &[], &[0, 1]), g(Rz, &[t], &[1]), g(Cx, &[], &[0, 1])],
        "ccx" | "toffoli" => vec![
            g(H, &[], &[2]),
            g(Cx, &[], &[1, 2]),
            g(Tdg, &[], &[2]),
            g(Cx, &[], &[0, 2]),
            g(T, &[], &[2]),
            g(Cx, &[], &[1, 2]),
            g(Tdg, &[], &[2]),
            g(Cx, &[], &[0, 2]),
            g(T, &[], &[1]),
            g(T, &[], &[2]),
            g(H, &[], &[2]),
            g(Cx, &[], &[0, 1]),
            g(T, &[], &[0]),
            g(Tdg, &[], &[1]),
            g(Cx, &[], &[0, 1]),
        ],
        // CSWAP(c; a, b) = CX(b, a)·CCX(c, a, b)·CX(b, a).
        "cswap" | "fredkin" => {
            let mut v = vec![g(Cx, &[], &[2, 1])];
            v.extend(realize("ccx", &[])?);
            v.push(g(Cx, &[], &[2, 1]));
            v
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use qf_sim::{C64, StateVector};
    use std::f64::consts::PI;

    const ALL: [&str; 36] = [
        "id", "i", "h", "x", "y", "z", "s", "sdg", "t", "tdg", "sx", "sxdg", "rx", "ry", "rz", "p",
        "u1", "u2", "u", "U", "u3", "cx", "CX", "cz", "cy", "ch", "swap", "crx", "cry", "crz",
        "cp", "cu1", "rzz", "ccx", "cswap", "phase",
    ];

    fn c(re: f64, im: f64) -> C64 {
        C64::new(re, im)
    }

    fn e(phi: f64) -> C64 {
        C64::from_polar(1.0, phi)
    }

    fn u(t: f64, f: f64, l: f64) -> Vec<Vec<C64>> {
        let (co, si) = ((t / 2.0).cos(), (t / 2.0).sin());
        vec![vec![c(co, 0.0), -e(l) * si], vec![e(f) * si, e(f + l) * co]]
    }

    fn controlled(m: &[Vec<C64>]) -> Vec<Vec<C64>> {
        let n = m.len();
        let mut out = vec![vec![c(0.0, 0.0); 2 * n]; 2 * n];
        for i in 0..n {
            out[i][i] = c(1.0, 0.0);
            for j in 0..n {
                out[n + i][n + j] = m[i][j];
            }
        }
        out
    }

    fn perm(map: &[usize]) -> Vec<Vec<C64>> {
        let mut out = vec![vec![c(0.0, 0.0); map.len()]; map.len()];
        for (col, row) in map.iter().enumerate() {
            out[*row][col] = c(1.0, 0.0);
        }
        out
    }

    /// The OpenQASM 3 `stdgates.inc` definition (first operand = most significant).
    fn reference(name: &str, p: &[f64]) -> Vec<Vec<C64>> {
        let t = p.first().copied().unwrap_or(0.0);
        let diag = |v: &[C64]| {
            (0..v.len())
                .map(|i| {
                    (0..v.len())
                        .map(|j| if i == j { v[i] } else { c(0.0, 0.0) })
                        .collect()
                })
                .collect::<Vec<Vec<C64>>>()
        };
        let one = c(1.0, 0.0);
        let h = 1.0 / 2f64.sqrt();
        match name {
            "id" | "i" => diag(&[one, one]),
            "h" => vec![vec![c(h, 0.0), c(h, 0.0)], vec![c(h, 0.0), c(-h, 0.0)]],
            "x" => perm(&[1, 0]),
            "y" => vec![
                vec![c(0.0, 0.0), c(0.0, -1.0)],
                vec![c(0.0, 1.0), c(0.0, 0.0)],
            ],
            "z" => diag(&[one, -one]),
            "s" => diag(&[one, e(PI / 2.0)]),
            "sdg" => diag(&[one, e(-PI / 2.0)]),
            "t" => diag(&[one, e(PI / 4.0)]),
            "tdg" => diag(&[one, e(-PI / 4.0)]),
            "sx" => vec![
                vec![c(0.5, 0.5), c(0.5, -0.5)],
                vec![c(0.5, -0.5), c(0.5, 0.5)],
            ],
            "sxdg" => vec![
                vec![c(0.5, -0.5), c(0.5, 0.5)],
                vec![c(0.5, 0.5), c(0.5, -0.5)],
            ],
            "rx" => u(t, -PI / 2.0, PI / 2.0),
            "ry" => u(t, 0.0, 0.0),
            "rz" => diag(&[e(-t / 2.0), e(t / 2.0)]),
            "p" | "u1" | "phase" => diag(&[one, e(t)]),
            "u2" => u(PI / 2.0, p[0], p[1]),
            "u" | "U" | "u3" => u(p[0], p[1], p[2]),
            "cx" | "CX" => controlled(&reference("x", &[])),
            "cy" => controlled(&reference("y", &[])),
            "cz" => controlled(&reference("z", &[])),
            "ch" => controlled(&reference("h", &[])),
            "crx" => controlled(&reference("rx", p)),
            "cry" => controlled(&reference("ry", p)),
            "crz" => controlled(&reference("rz", p)),
            "cp" | "cu1" => controlled(&reference("p", p)),
            "rzz" => diag(&[e(-t / 2.0), e(t / 2.0), e(t / 2.0), e(-t / 2.0)]),
            "swap" => perm(&[0, 2, 1, 3]),
            "ccx" => perm(&[0, 1, 2, 3, 4, 5, 7, 6]),
            "cswap" => perm(&[0, 1, 2, 3, 4, 6, 5, 7]),
            other => panic!("no reference for {other}"),
        }
    }

    fn probe() -> StateVector {
        let amps: Vec<C64> = (0..8)
            .map(|k| c((0.3 + 0.17 * k as f64).sin(), (1.1 * k as f64).cos() * 0.4))
            .collect();
        let norm = amps.iter().map(C64::norm_sqr).sum::<f64>().sqrt();
        StateVector::from_amplitudes(amps.into_iter().map(|a| a / norm).collect()).unwrap()
    }

    /// Apply `m` with operand k on simulator qubit `qs[k]`.
    fn apply_dense(s: &StateVector, m: &[Vec<C64>], qs: &[usize]) -> Vec<C64> {
        let a = s.amplitudes();
        let k = qs.len();
        let sub = |x: usize| {
            qs.iter()
                .enumerate()
                .fold(0, |acc, (j, q)| acc | (((x >> q) & 1) << (k - 1 - j)))
        };
        let with = |x: usize, r: usize| {
            qs.iter().enumerate().fold(x, |acc, (j, q)| {
                (acc & !(1 << q)) | (((r >> (k - 1 - j)) & 1) << q)
            })
        };
        let mut out = vec![c(0.0, 0.0); a.len()];
        for (x, amp) in a.iter().enumerate() {
            let col = sub(x);
            for (row, mrow) in m.iter().enumerate() {
                out[with(x, row)] += mrow[col] * amp;
            }
        }
        out
    }

    #[test]
    fn realizations_match_stdgates_up_to_global_phase() {
        let qs = [2usize, 0, 1];
        for name in ALL {
            let (arity, nparams) = signature(name).unwrap();
            for angles in [vec![0.37, -1.21, 2.53], vec![PI / 3.0, PI / 5.0, -PI / 7.0]] {
                let p = &angles[..nparams];
                let want = apply_dense(&probe(), &reference(name, p), &qs[..arity]);
                let mut got = probe();
                for (g, gp, gq) in realize(name, p).unwrap() {
                    assert!(gq.iter().all(|i| *i < arity), "{name}");
                    let ops: Vec<u32> = gq.iter().map(|i| qs[*i] as u32).collect();
                    got.apply_gate(g, &gp, &ops).unwrap();
                }
                let overlap: C64 = want
                    .iter()
                    .zip(got.amplitudes())
                    .map(|(w, g)| w.conj() * g)
                    .sum();
                assert!(
                    (overlap.norm() - 1.0).abs() < 1e-10,
                    "{name}({p:?}): overlap {}",
                    overlap.norm()
                );
                let exact = !up_to_phase(name);
                if exact && arity > 1 {
                    // Controlled gates must be exact: no hidden relative phase.
                    assert!(
                        (overlap - c(1.0, 0.0)).norm() < 1e-9,
                        "{name} differs by phase {overlap}"
                    );
                }
            }
        }
    }
}
