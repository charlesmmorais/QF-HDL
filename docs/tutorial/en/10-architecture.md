# Lesson 10 — Architecture design

[Contents](README.md) · Previous: [Evidence and reproducibility](09-evidence.md)

**Goal:** compare candidate architectures for the same problem, understand why algorithm and hardware must be designed together, and take the result to other tools.

## The concept

Designing a quantum computer means choosing trade-offs.
More couplers make routing easier, but often cost slower or noisier gates.
QF-HDL lets you test those trade-offs before building the hardware: the same fabric descriptions and the same contracts serve to evaluate alternatives.

This lesson compares **two equivalent circuits** on **two fabrics** with the same number of sites.
It is a miniature version of the manuscript's hypothesis H3 (§14), the co-design of algorithm and topology.

## The program

<!-- file: architecture.qfhdl -->
```qfhdl
// Lesson 10: two equivalent GHZ circuits and two candidate architectures.
qfhdl 0.1;

// Fan-out: the first qubit controls every other qubit.
module Fan<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}

// Chain: each qubit passes the correlation to the next one.
module Chain<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[i - 1], q[i]; }
    let result = measure q;
    discard q;
    return result;
}

// A line: cheap to build, but distant sites need routing.
fabric Line5 {
    sites 5;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    connect 3 <-> 4;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration x = 50ns;
    duration z = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration reset = 500ns;
    error h = 0.001;
    error x = 0.001;
    error z = 0.001;
    error cx = 0.01;
    error measure = 0.02;
    error reset = 0.01;
}

// A star: one hub coupled to every other site, at the price of a slower CX.
fabric Star5 {
    sites 5;
    connect 0 <-> 1;
    connect 0 <-> 2;
    connect 0 <-> 3;
    connect 0 <-> 4;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration x = 50ns;
    duration z = 50ns;
    duration cx = 150ns;
    duration measure = 800ns;
    duration reset = 500ns;
    error h = 0.001;
    error x = 0.001;
    error z = 0.001;
    error cx = 0.015;
    error measure = 0.02;
    error reset = 0.01;
}

deploy Fan<5> on Line5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}

deploy Fan<5> on Star5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}

deploy Chain<5> on Line5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}

deploy Chain<5> on Star5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
```

What is new:

- A file can hold several modules, fabrics and deployments. `--deploy Module@Fabric` chooses which one to compile.
- `error cx = 0.01` declares the error probability of each `cx`; together with the other `error` lines it feeds the `risk` metric. Every operation the plan uses needs a rate: if one is missing, `risk` is unknown rather than computed from the others, and a `require risk` cannot be decided. The values are illustrative.
- No `place`: the compiler is free to choose among the 5! = 120 placements.

## The two circuits are equivalent

Before comparing costs, confirm that both modules do the same thing:

```console
$ qf check architecture.qfhdl
ok: 0 error(s), 0 warning(s); 2 callable(s), 2 fabric(s), 4 deployment(s)
$ qf run architecture.qfhdl -m Fan --args 5
outcome result[0] result[1] result[2] result[3] result[4]  1024 shots, seed 85961500
  00000      511  ████████████████████                      exact 0.500000
  11111      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
$ qf run architecture.qfhdl -m Chain --args 5
outcome result[0] result[1] result[2] result[3] result[4]  1024 shots, seed 85961500
  00000      511  ████████████████████                      exact 0.500000
  11111      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

The exact distributions agree.
(In fact, both circuits prepare the same 5-qubit GHZ state, not just the same statistics.)

## Four combinations

```console
$ qf build architecture.qfhdl --deploy Fan@Line5 --no-qfc
Fan@Line5  best found, not proven optimal — best of all 120 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      bridge
  placement   q[0]→2  q[1]→1  q[2]→0  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 6 · depth 5 · latency 1.2 µs · risk 0.1623
  strategies
    line 8   direct          sites 2 and 1 are adjacent
    line 8   bridge          4-CX bridge over 2 hops; sites [1] restored for any state
    line 8   direct          sites 2 and 3 are adjacent
    line 8   bridge          4-CX bridge over 2 hops; sites [3] restored for any state
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
$ qf build architecture.qfhdl --deploy Fan@Star5 --no-qfc
Fan@Star5  optimal (two_qubit_gates = 4; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap
  placement   q[0]→0  q[1]→1  q[2]→2  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 4 · depth 6 · latency 1.45 µs · risk 0.1625
  strategies
    line 8   direct          sites 0 and 1 are adjacent
    line 8   direct          sites 0 and 2 are adjacent
    line 8   direct          sites 0 and 3 are adjacent
    line 8   direct          sites 0 and 4 are adjacent
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
$ qf build architecture.qfhdl --deploy Chain@Line5 --no-qfc
Chain@Line5  optimal (two_qubit_gates = 4; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap
  placement   q[0]→0  q[1]→1  q[2]→2  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 4 · depth 6 · latency 1.25 µs · risk 0.1422
  strategies
    line 18  direct          sites 0 and 1 are adjacent
    line 18  direct          sites 1 and 2 are adjacent
    line 18  direct          sites 2 and 3 are adjacent
    line 18  direct          sites 3 and 4 are adjacent
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
$ qf build architecture.qfhdl --deploy Chain@Star5 --no-qfc
Chain@Star5  best found, not proven optimal — best of all 120 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      swap
  placement   q[0]→1  q[1]→0  q[2]→2  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 10 · depth 12 · latency 2.35 µs · risk 0.2532 · swaps 2
  strategies
    line 18  direct          sites 1 and 0 are adjacent
    line 18  direct          sites 0 and 2 are adjacent
    line 18  swap            1 SWAP(s); final layout free
    line 18  swap            1 SWAP(s); final layout free
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
```

In short:

| Circuit | Fabric | Two-qubit gates | Latency | `risk` | Quality |
|---|---|---|---|---|---|
| Fan-out | Line | 6 | 1.20 µs | 0.1623 | best found |
| Fan-out | Star | 4 | 1.45 µs | 0.1625 | optimal (in scope) |
| Chain | Line | 4 | 1.25 µs | 0.1422 | optimal (in scope) |
| Chain | Star | 10 | 2.35 µs | 0.2532 | best found |

What the table teaches:

- **There is no best architecture in the abstract.** The fan-out matches the star (every `cx` starts at the hub); the chain matches the line (every `cx` joins neighbors). Swap the pairs and the cost soars: the chain on the star needs 10 two-qubit gates.
- **Fewer gates does not mean faster.** The fan-out on the line uses 6 gates but finishes before the fan-out on the star, which uses 4: the bridges work in parallel, and the line's `cx` is faster.
- **Risk summarizes the declared errors.** `risk` is Σ −ln(1 − eᵢ) over every operation of the plan, each with its declared error (manuscript §7.2); under the assumption of independent errors, the probability of no failure is e^(−risk). For the chain on the line, e^(−0.1422) ≈ 86.7%. It is a model indicator, not a measured fidelity.

## Take the result to other tools

The chosen plan can be exported to OpenQASM 3 and imported back:

```console
$ qf export architecture.qfhdl --deploy Chain@Line5 -o chain.qasm
info: QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
$ qf import chain.qasm
qfhdl 0.1;
// Imported from OpenQASM 3.0 by qf-hdl 0.1.0.
module Chain() -> bit[5] {
    qubit q[5];
    h q[0];
    cx q[0], q[1];
    cx q[1], q[2];
    cx q[2], q[3];
    cx q[3], q[4];
    let c0 = measure q[0];
    let c1 = measure q[1];
    let c2 = measure q[2];
    let c3 = measure q[3];
    let c4 = measure q[4];
    discard q;
    return [c0, c1, c2, c3, c4];
}
```

The file `chain.qasm` can be opened by other tools that read OpenQASM 3.
The export carries the verifier's verdict. A refuted plan is never exported. A plan the verifier could not decide (for instance a `require latency` on a fabric without durations) is exported marked `NOT VERIFIED`. With `--require-verified`, such a plan is refused instead, and every undecided check is listed with what would make it decidable.
The import yields an ordinary QF-HDL module: the fabric and the contract are not part of OpenQASM and do not come back.

## Exercise

Require at most 4 two-qubit gates for the fan-out on the line.
Add `require two_qubit_gates <= 4;` right after `deploy Fan<5> on Line5 {`.

<!-- edit: architecture.qfhdl | deploy Fan<5> on Line5 { | deploy Fan<5> on Line5 {\n    require two_qubit_gates <= 4; -->

<details>
<summary>Answer</summary>

```console fails
$ qf build architecture.qfhdl --deploy Fan@Line5 --no-qfc
error[E4006]: no plan satisfies the hard constraints in the explored space
  --> architecture.qfhdl:69:5
   |
69 |     require two_qubit_gates <= 4;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ not met by the closest candidate
   = note: explored all 120 placements × 4 policies; the closest candidate violates `two_qubit_gates <= 4`
   = note: other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility
   = rule: §7.2 absence of a heuristic solution does not prove infeasibility

Fan@Line5  no plan found (not a proof) — explored all 120 placements × 4 policies; the closest candidate violates `two_qubit_gates <= 4`
  no plan
```

But the chain prepares the same state on the same line with 4 gates!
The contradiction is only apparent: the compiler synthesizes **the circuit you wrote**, gate by gate, and does not rewrite the algorithm.
Replacing the fan-out with the chain is a design decision that stays with you, which is why the message says *not a proof*.

</details>

## Final challenge

Design your own 5-site fabric, for example a ring (the line plus `connect 4 <-> 0`) or a T, with durations and errors of your choice.
Add deployments of both circuits and fill in a new row of the table.
Does any fabric beat the line for both circuits at once? At what cost?

There is no single answer: this is the kind of question QF-HDL was built to help answer, with verifiable evidence.

## Where to go next

- **QF Studio** ([`studio/`](../../../studio/README.md)): the same analyses, with views of the fabric, the timeline, the circuit and the state, and a Learn mode with graded exercises.
- **AI agents:** `qf mcp` exposes the same tools to assistants compatible with the Model Context Protocol (manuscript §13), with the same verification.
- **The specification:** the [manuscript](../../spec/QF-HDL-v0.1-Research-Manuscript.md) details the semantics (§6), synthesis (§7), the research hypotheses (§14) and the roadmap (§15).
- **Contributing:** see [CONTRIBUTING.md](../../../CONTRIBUTING.md). Questions about the specification have their own issue form.

## Summary

- Equivalent circuits can have very different costs on the same fabric: algorithm and architecture are designed together.
- Contracts and preferences make trade-offs explicit; `risk` summarizes the declared errors under a simple model.
- `qf export` takes plans to OpenQASM 3 with a loss report; `qf import` brings programs back.
- The compiler preserves the circuit you wrote: it does not swap your algorithm for another one.
