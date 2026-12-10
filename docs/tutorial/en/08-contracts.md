# Lesson 8 — Synthesis contracts

[Contents](README.md) · Previous: [Fabrics](07-fabrics.md) · Next: [Evidence and reproducibility](09-evidence.md)

**Goal:** tell the compiler what a plan **must** satisfy and what it **should prefer**, and interpret the answer when no plan works.

## The concept

A deployment can carry a **synthesis contract** (manuscript §7):

- `require` declares **hard constraints**. A plan that violates any of them is rejected.
- `prefer` declares **ordered objectives**. The first one decides; the second only breaks ties among plans equal on the first, and so on (lexicographic order).

The available metrics include `qubits`, `two_qubit_gates`, `depth`, `latency` and `risk` (manuscript §7.2).

## The program

This program's fabric has something new: a **switchable coupler** between the ends of the line, off at the start.
Switching it on takes 300 ns (`duration configure`), but allows a direct `cx` between sites 0 and 3.

<!-- file: contract.qfhdl -->
```qfhdl
// Lesson 8: a synthesis contract. The qubits are pinned to the two ends of a line
// with a switchable long-range coupler, and the plan must finish within 2 µs.
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
}

deploy Bell on AdaptiveLine {
    place ctrl at 0;
    place target at 3;
    require qubits <= 4;
    require latency <= 2us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
```

```console
$ qf build contract.qfhdl --no-qfc
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap+couplers
  placement   a→0  b→3
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 8   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (15 independent checks)
```

The compiler compared 8 policies, some with and some without reconfiguration, and chose to switch the coupler on.
Two lines deserve attention:

- **`optimal`, with a scope.** This time the label is `optimal`, and the sentence after it says in what sense: in gate-by-gate synthesis, every logical `cx` needs at least one native two-qubit gate, and the plan uses exactly one. Optimality holds for that metric and that scope, not for everything.
- **`require`.** Each constraint is shown with ✔ and was also checked by the independent verifier. The 1.25 µs latency adds up `h` (50 ns), the reconfiguration (300 ns), the `cx` (100 ns) and the measurement (800 ns).

## When no plan works

`contract-impossible.qfhdl` is the same program with `require latency <= 500ns;`.
The measurement alone takes 800 ns:

```console fails
$ qf build contract-impossible.qfhdl --no-qfc
error[E4006]: no plan satisfies the hard constraints in the explored space
  --> contract-impossible.qfhdl:32:5
   |
32 |     require latency <= 500ns;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^ not met by the closest candidate
   = note: explored all 1 placements × 8 policies; the closest candidate violates `latency <= 500ns`
   = note: other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility
   = rule: §7.2 absence of a heuristic solution does not prove infeasibility

Bell@AdaptiveLine  no plan found (not a proof) — explored all 1 placements × 8 policies; the closest candidate violates `latency <= 500ns`
  no plan
```

Read the answer carefully: the compiler does **not** say the contract is impossible.
It says no plan in the explored space meets it, points at the constraint the closest candidate violates, and reminds you that other strategies (moving atoms, teleporting qubits) are outside the current engine.

QF-HDL tells the two situations apart with different codes (manuscript §12.4):

| Code | Label | Meaning |
|---|---|---|
| E4001 | `proven_infeasible` | There is a proof that no plan can meet the contract, for example asking for fewer qubits than the module uses. |
| E4006 | `no_plan_found` | No plan was found; this is **not** a proof of impossibility. |

In this example, *you* know the contract is impossible, because the measurement alone exceeds the bound.
The compiler does not derive that latency lower bound yet, so it does not claim more than it knows.

## Exercise

Swap the order of the preferences in `contract.qfhdl`, putting `prefer minimize latency;` before `prefer minimize two_qubit_gates;`.
What does the compiler choose now?

<!-- edit: contract.qfhdl | prefer minimize two_qubit_gates;\n    prefer minimize latency; | prefer minimize latency;\n    prefer minimize two_qubit_gates; -->

<details>
<summary>Answer</summary>

```console
$ qf build contract.qfhdl --no-qfc
Bell@AdaptiveLine  best found, not proven optimal — best of all 1 placements × 8 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→3
  metrics     qubits 3 · two-qubit gates 5 · depth 5 · latency 1.15 µs
  strategies
    line 8   clean_transfer  2 clean transfer(s) (4 CX)
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (15 independent checks)
```

The compiler now prefers latency: instead of paying 300 ns to switch the coupler on, it brings the state of `b` next to `a` through **clean transfers**.
Because the sites along the way are in |0⟩, each step costs 2 `cx` instead of a SWAP's 3: this is **state-aware** synthesis (manuscript §7.4).
The plan is 100 ns faster but uses 5 two-qubit gates instead of 1.

The two plans are the output's `Pareto set 2`: neither dominates the other, and the order of the preferences decides.
There is no "best plan" without saying best at what.

</details>

## Summary

- `require` rejects plans; `prefer` ranks the accepted ones, lexicographically.
- Fabrics can have switchable couplers; the compiler decides whether reconfiguring is worth it.
- `optimal` always comes with a metric and a scope; `no plan found` (E4006) is not a proof of impossibility, unlike E4001.
- Changing the order of the preferences changes the plan: trade-offs are explicit.
