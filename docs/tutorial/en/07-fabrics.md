# Lesson 7 — Fabrics: hardware enters the picture

[Contents](README.md) · Previous: [Teleportation](06-teleportation.md) · Next: [Synthesis contracts](08-contracts.md)

**Goal:** describe hardware with `fabric`, deploy a module on it with `deploy`, and understand what the compiler does when two qubits that must interact are not neighbors.

## The concept

So far, any pair of qubits could receive a `cx`.
On a real chip that is not true: qubits sit on **sites**, and only some pairs of sites have a **coupler** that allows two-qubit gates.

QF-HDL keeps three things apart (manuscript §5.2 and §7.1):

- the **module**, which says *what* to compute, without mentioning hardware;
- the **fabric**, which describes the hardware: sites, couplers, native gates and durations;
- the **deployment** (`deploy`), which binds a module to a fabric and says how to judge the possible plans.

The compiler turns the logical circuit into a **physical plan** for the fabric.
This process is called **synthesis**, and it involves choosing where each qubit lives (**placement**) and how to realize interactions between distant sites (**routing**).

## The program

<!-- file: line.qfhdl -->
```qfhdl
// Lesson 7: a GHZ state deployed on a line of four sites.
qfhdl 0.1;

module GHZ<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}

fabric Line4 {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration x = 50ns;
    duration z = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration reset = 500ns;
}

deploy GHZ<4> on Line4 {
    place data[0] at 0;
    prefer minimize two_qubit_gates;
}
```

- `@port(data)` gives the qubits an **exported label**, so the deployment can refer to them without depending on the module's internal names.
- `sites 4` and the `connect` lines describe a line: 0 — 1 — 2 — 3.
- `native` lists the gates the hardware runs directly.
- The durations are **illustrative**: they let the compiler estimate latency; they are not the calibration of a real chip.
- `place data[0] at 0` pins the first qubit to site 0.
- `prefer minimize two_qubit_gates` asks the compiler to prefer plans with fewer two-qubit gates, usually the noisiest ones.

The problem: `q[0]` must interact with `q[1]`, `q[2]` and `q[3]`, but on a line it has only one neighbor.

## Compile

`qf build` synthesizes the plan and verifies it:

```console
$ qf build line.qfhdl --no-qfc
GHZ@Line4  best found, not proven optimal — best of all 6 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      swap
  placement   q[0]→0  q[1]→1  q[2]→2  q[3]→3
  metrics     qubits 4 · two-qubit gates 5 · depth 7 · latency 1.35 µs · swaps 2
  strategies
    line 7   direct          sites 0 and 1 are adjacent
    line 7   swap            1 SWAP(s); final layout free
    line 7   swap            1 SWAP(s); final layout free
  explored    24 candidates (6 placements × 4 policies), exhaustive; Pareto set 2
  verifier    verified (13 independent checks)
```

(`--no-qfc` skips writing the evidence file, the subject of lesson 9.)

Line by line:

- **The quality label.** `best found, not proven optimal` says this is the best plan among those the compiler explored, **not** that it is the best possible. The compiler never calls something optimal unless it has proven it (manuscript §12.4).
- **`policy` and `strategies`.** For each `cx`, the compiler shows the strategy used and the source line it came from. The first interaction is direct (neighboring sites); for the others, a **SWAP** exchanges two qubits to bring them closer.
- **`placement`.** With `q[0]` pinned to site 0, there are 3! = 6 ways to place the others; for each one, 4 routing policies. Exploring the 24 candidates is **exhaustive**.
- **`Pareto set 2`.** Two candidates are non-dominated: neither is better than the other on every metric. The declared preference picks between them.
- **`verifier`.** A verifier independent of the synthesizer redoes 13 checks on the plan (native gates, connectivity, placement, timing, a recount of every metric the contract can name, equivalence with the logical circuit and others). A plan leaves the compiler only after passing it.

## The physical circuit

`qf export --physical` shows the plan as an OpenQASM 3 program, the most common exchange language between quantum tools:

```console
$ qf export line.qfhdl --physical
OPENQASM 3.0;
include "stdgates.inc";
// Translation by qf-hdl 0.1.0 from `GHZ`.
// Physical plan verified by the independent verifier (qf-verify).
// q[0] = s0 (@port data[0])
// q[1] = s1 (@port data[1])
// q[2] = s2 (@port data[2])
// q[3] = s3 (@port data[3])
qubit[4] q;
bit[4] c; // c[0] = result[0], c[1] = result[1], c[2] = result[2], c[3] = result[3]
h q[0];
cx q[1], q[0];
cx q[0], q[1];
cx q[2], q[1];
cx q[1], q[2];
cx q[2], q[3];
c[0] = measure q[2];
c[1] = measure q[0];
c[2] = measure q[1];
c[3] = measure q[3];
// discard q[0]
// discard q[1]
// discard q[2]
// discard q[3]
info: QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
```

Here `q[i]` is **site** i, not the logical qubit.
Two observations:

- **Why only 5 two-qubit gates?** A SWAP costs 3 `cx`, so the naive count is 1 + 3 + 1 + 3 + 1 = 9. But each SWAP starts with the same `cx` that was just applied, and two equal `cx` in a row cancel. The compiler's local optimizer removes those pairs, leaving 5.
- **The final map changed.** Because the SWAPs moved `q[0]` to site 2, the measurement of `result[0]` reads site 2 (`c[0] = measure q[2]`). The compiler records the final map; `final layout free` in the output of `qf build` says the deployment allowed it.

The two `info:` lines are the export's **loss report**: what QF-HDL guarantees and OpenQASM 3 does not express.
Nothing is lost silently.

## Placement matters

Now pin `q[0]` to site 1, in the middle of the line (`line-center.qfhdl` is `line.qfhdl` with `place data[0] at 1;`):

```console
$ qf build line-center.qfhdl --no-qfc
GHZ@Line4  best found, not proven optimal — best of all 6 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      bridge
  placement   q[0]→1  q[1]→2  q[2]→3  q[3]→0
  metrics     qubits 4 · two-qubit gates 4 · depth 4 · latency 1.1 µs
  strategies
    line 7   direct          sites 1 and 2 are adjacent
    line 7   bridge          4-CX bridge over 2 hops; sites [2] restored for any state
    line 7   direct          sites 1 and 0 are adjacent
  explored    24 candidates (6 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (13 independent checks)
```

In the middle of the line, `q[0]` has two neighbors, and the remaining qubit is reached by a **bridge**: four `cx` that perform the interaction at a distance and return the intermediate site to its original state, without moving anyone.
With pair cancellation, the plan has 4 two-qubit gates and takes 1.1 µs, better than the previous one on both metrics.

## What is the minimum cost?

The compiler's strategies are heuristics.
To know the **exact** minimum cost of a long-range `cx`, use the oracle, which runs an exhaustive search:

```console
$ qf oracle --qubits 4 --control 0 --target 3
min CX = 7 CX(q0 → q3) on a 4-qubit line, output permutation allowed
  sequence    cx 0,1; cx 1,0; cx 0,1; cx 1,2; cx 2,1; cx 1,2; cx 2,3
  permutation [1, 2, 0, 3]
  breadth-first search over GF(2) linear reversible maps (exact) (3779 states explored)
$ qf oracle --qubits 4 --control 0 --target 3 --restore
min CX = 8 CX(q0 → q3) on a 4-qubit line, layout restored
  sequence    cx 0,1; cx 1,2; cx 2,3; cx 1,2; cx 0,1; cx 1,2; cx 2,3; cx 1,2
  breadth-first search over GF(2) linear reversible maps (exact) (7668 states explored)
```

For a `cx` between the ends of a 4-site line, the minimum is 7 if the qubits may end in a different order, and 8 if the original order must be restored.
These numbers are **proofs**, not estimates: the breadth-first search goes through every possible transformation until it finds the first one that works (manuscript, Appendix A.2).

## Exercise

Pin `q[0]` to site 2 (edit `line.qfhdl`) and compile.
The result should be equivalent to that of `line-center.qfhdl`: why?

<details>
<summary>Answer</summary>

The line is symmetric: site 2 has two neighbors, like site 1, and the remaining qubit is two steps away, as before.
You should get another bridge with 4 two-qubit gates and 1.1 µs, mirrored.

</details>

## Summary

- `fabric` describes the hardware; `deploy` binds a module to a fabric; `place` pins qubits to sites through `@port` labels.
- Distant interactions are routed by SWAP (moves qubits) or bridge (does not); the optimizer cancels redundant gates.
- Every result carries an honest quality label and goes through an independent verifier.
- `qf oracle` computes the exact minimum cost of a long-range `cx` on a line.
