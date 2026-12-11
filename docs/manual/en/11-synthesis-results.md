# 11. Synthesis results and quality labels

[Contents](README.md) · Previous: [Deployments and Synthesis Contracts](10-deployments-and-contracts.md) · Next: [Independent verifier](12-verifier.md)

`qf build` synthesizes a deployment: it searches for physical plans for the module on the fabric, chooses one according to the contract, checks it again with the independent verifier and records the evidence. This chapter describes the search, what it answers and how to read the answer. There is no new syntax: everything follows from the `deploy` of [chapter 10](10-deployments-and-contracts.md).

## Semantics

### Steps

1. **Elaboration.** The module is elaborated and the contract is validated (E4003, E4004, E1014, E4005).
2. **Proven infeasibility.** Before any search, the compiler looks for proofs that no plan satisfies the contract: the module has more qubits than the fabric has sites (E2001), or a `require` contradicts a lower bound valid for every plan (E4001).
3. **Enumeration.** Each candidate is an initial placement combined with a routing policy.
4. **Evaluation.** Each candidate is routed, decomposed into native operations, simplified locally and scheduled; its metrics are measured and every `require` is evaluated. The candidate's status is `accepted` (all true), `inconclusive` (some unknown, none false) or `rejected` (some false).
5. **Ordering.** Candidates are ordered by status (`accepted` before `inconclusive`, before `rejected`) and then by the objectives, as described in [chapter 10](10-deployments-and-contracts.md). The first one is the chosen plan.
6. **Verification.** Only the chosen plan is checked again ([chapter 12](12-verifier.md)); the other candidates are evaluated, not verified.
7. **Evidence.** The result is recorded in a QFC file ([chapter 13](13-qfc-evidence.md)).

### Placements and policies

Qubits with `place` have a fixed site. The others are distributed over the free sites: if there are at most 5,040 arrangements, all of them are enumerated and the exploration is **exhaustive**; otherwise the compiler generates heuristic placements, one per starting site, guided by the module's interaction graph, and the exploration is declared **non-exhaustive**.

Each placement is combined with each routing policy:

| Policy | Interaction between non-neighboring sites |
|---|---|
| `swap` | SWAP chain to the neighborhood; the final map is free. |
| `swap-restored` | SWAP chain there and back; the map is restored. |
| `bridge` | CX bridge along the path, with 4(d − 1) CX; every site is restored. |
| `clean-transfer` | Transfer of the identity into sites proven to be in \|0⟩, with 2 CX per hop; SWAP if needed. |

On a fabric with switchable couplers, each policy also appears with the suffix `+couplers`, which allows switching a coupler on and interacting directly. In the output, each interaction appears with the strategy used: `direct`, `coupler`, `swap`, `swap_restored`, `bridge`, `clean_transfer` or `relabel` (a logical SWAP realized by relabelling alone, without gates).

Clean transfer relies on unused sites starting in |0⟩ and uncorrelated; this assumption is recorded in the plan. The engine does not synthesize physical movement or teleportation.

### Quality labels

The result has exactly one quality label:

| Label | Text | Meaning |
|---|---|---|
| `optimal` | `optimal (m = v; scope)` | The first objective reaches a proven lower bound. It holds for that metric and within that scope, not globally. |
| `best_found` | `best found, not proven optimal` | The best plan found, stating whether the exploration was exhaustive. It is not a proof of optimality. |
| `inconclusive` | `inconclusive` | The chosen plan has undecided constraints (W4002). It is not accepted as a verified plan for the contract. |
| `proven_infeasible` | `proven infeasible` | There is a proof that no plan satisfies the contract (E4001 or E2001). It lists the reasons. |
| `no_plan_found` | `no plan found (not a proof)` | No explored candidate satisfies the constraints (E4006). It is not a proof of infeasibility. |

**Lower bounds.** `optimal` is assigned only when the first objective is a metric with a proven lower bound and the plan reaches it:

| Metric | Lower bound | Scope |
|---|---|---|
| `qubits` | number of qubits of the module | No plan uses fewer sites than the module has qubits. |
| `two_qubit_gates` | number of logical `cx` and `cz` | Gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate. |
| `swaps` | 0 | — |

The same bounds, and `gates` ≥ 0, serve to prove E4001: the compiler analyses conjunctions of atoms `m <= c`, `m < c` and `m == c`. It does not derive lower bounds for `latency`, `depth` or `risk`; a contract that is impossible on these metrics results in E4006, not E4001.

**Pareto set.** Among the candidates that are not rejected, those not dominated on the axes `two_qubit_gates`, `latency`, `depth`, `qubits`, `risk` and `preserve_layout`, up to 32, without repeated metrics. None of them is better than another on every axis: the order of the objectives decides.

### Text output

| Line | Content |
|---|---|
| header | `Module@Fabric`, the quality label and its justification. |
| `policy` | The policy of the chosen plan. |
| `placement` | The initial site of each logical qubit. |
| `metrics` | The known metrics; unknown ones are omitted. Reconfigurations appear when there are any. |
| `strategies` | The strategy of each two-qubit interaction, with the source line. |
| `require` | Each constraint: ✔ true, ✘ false, `?` unknown. |
| `explored` | Candidates, placements, policies, whether the exploration was exhaustive and the size of the Pareto set. |
| `verifier` | The verifier's verdict and the number of checks ([chapter 12](12-verifier.md)). |
| `wrote` | The QFC file written and the beginning of its hash ([chapter 13](13-qfc-evidence.md)). |

`qf build` ends with exit code 0 only if the verifier's verdict is `verified`; otherwise with exit code 1. With `--json`, the answer follows the `qf.build.v1` schema: `deploy`, `synthesis` (schema `qf.synthesis.v1`, with `plan`, `alternatives`, `pareto`, `exploration`, `lower_bounds`, `quality` and `objectives`), `warnings`, `verification`, `qfc` and, if a file was written, `written`. In the JSON objects, an unknown metric is `null`.

## Rules and limits

- Up to 5,040 placements per policy are enumerated exhaustively.
- The reported Pareto set has at most 32 candidates.
- Only the chosen plan is verified.
- The order is total and deterministic: the same source, with the same tool version, produces the same plan.

## Diagnostics

| Code | When |
|---|---|
| [E2001](17-diagnostics.md#e2001--interaction-without-viable-realization) | More qubits than sites, or no realizable candidate. Label `proven_infeasible`. |
| [E4001](17-diagnostics.md#e4001--hard-constraint-violated) | A `require` contradicts a lower bound. Label `proven_infeasible`. |
| [W4002](17-diagnostics.md#w4002--hard-constraint-not-verifiable) | Unknown constraint on the chosen plan. Label `inconclusive`. |
| [E4006](17-diagnostics.md#e4006--no-plan-found) | The best candidate still violates some constraint. Label `no_plan_found`. |

## Example

With the qubits on neighboring sites and `two_qubit_gates` as the first objective, the plan reaches the lower bound:

<!-- file: optimal.qfhdl -->
```qfhdl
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

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 1;
    prefer minimize two_qubit_gates;
}
```

```console
$ qf build optimal.qfhdl --no-qfc
Bell@Line  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap
  placement   a→0  b→1
  metrics     qubits 2 · two-qubit gates 1 · depth 3 · latency 950 ns
  strategies
    line 6   direct          sites 0 and 1 are adjacent
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 1
  verifier    verified (13 independent checks)
```

Asking for fewer sites than the module has qubits is provably impossible:

<!-- file: too-few-qubits.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a, b;
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, cx, measure };
}

deploy Bell on Line {
    require qubits <= 1;
}
```

```console fails
$ qf build too-few-qubits.qfhdl --no-qfc
error[E4001]: `require qubits <= 1` cannot be satisfied
  --> too-few-qubits.qfhdl:21:5
   |
21 |     require qubits <= 1;
   |     ^^^^^^^^^^^^^^^^^^^^ provably violated
   = note: every plan has `qubits` ≥ 2, so `qubits <= 1` cannot hold
   = rule: §7.2 hard constraints

Bell@Line  proven infeasible — ["every plan has `qubits` ≥ 2, so `qubits <= 1` cannot hold"]
  no plan
```

Asking for a latency below that of one measurement is also impossible, but the compiler does not derive latency lower bounds and answers `no plan found`, which is not a proof:

<!-- file: too-fast.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a, b;
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, cx, measure };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
}

deploy Bell on Line {
    require latency <= 500ns;
}
```

```console fails
$ qf build too-fast.qfhdl --no-qfc
error[E4006]: no plan satisfies the hard constraints in the explored space
  --> too-fast.qfhdl:24:5
   |
24 |     require latency <= 500ns;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^ not met by the closest candidate
   = note: explored all 6 placements × 4 policies; the closest candidate violates `latency <= 500ns`
   = note: other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility
   = rule: §7.2 absence of a heuristic solution does not prove infeasibility

Bell@Line  no plan found (not a proof) — explored all 6 placements × 4 policies; the closest candidate violates `latency <= 500ns`
  no plan
```

A fabric without edges does not realize `cx`:

<!-- file: unconnected.qfhdl -->
```qfhdl
qfhdl 0.1;

module Pair() -> bit[2] {
    qubit a, b;
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Split {
    sites 2;
    native { h, cx, measure };
}

deploy Pair on Split {}
```

```console fails
$ qf build unconnected.qfhdl --no-qfc
error[E2001]: sites 0 and 1 are not connected in `Split`
 --> unconnected.qfhdl:6:5
  |
6 |     cx a, b;
  |     ^^^^^^^^ no viable realization on `Split`
  = rule: §6.2 interaction without viable realization

Pair@Split  proven infeasible — ["sites 0 and 1 are not connected in `Split`"]
  no plan
```

## See also

- Tutorial, [Lesson 8 — Synthesis contracts](../../tutorial/en/08-contracts.md) and [Lesson 10 — Architecture design](../../tutorial/en/10-architecture.md).
- [CLI](16-cli.md#qf-build) for the options of `qf build`.

## Specification

- Manuscript, [§7.4 Adaptive Synthesis Engine and state-aware analysis](../../spec/QF-HDL-v0.1-Research-Manuscript.md#74-adaptive-synthesis-engine-and-state-aware-analysis).
- Manuscript, [§12.4 Compilation evidence](../../spec/QF-HDL-v0.1-Research-Manuscript.md#124-compilation-evidence): stable labels of revision 4.
