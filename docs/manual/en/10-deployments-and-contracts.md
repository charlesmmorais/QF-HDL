# 10. Deployments and Synthesis Contracts

[Contents](README.md) · Previous: [Fabrics](09-fabrics.md) · Next: [Synthesis results](11-synthesis-results.md)

A deployment (`deploy`) binds a module to a fabric and declares its Synthesis Contract: where certain qubits start (`place`), what every accepted plan must satisfy (`require`) and what the compiler should prefer among the accepted plans (`prefer minimize`). The contract bounds the space of solutions; it does not prescribe each routing operation.

## Syntax

```ebnf
deploy      = "deploy" , id , [ generic_args ] , "on" , id , "{" , { rule } , "}" ;
rule        = "place" , indexed_id , "at" , integer , ";"
            | "require" , expr , ";"
            | "prefer" , "minimize" , id , ";" ;
```

## Semantics

**Target.** `deploy M on F { … }` synthesizes the module `M`, with the given generic arguments (`deploy GHZ<3> on F`), on the fabric `F`; both are declared in the same file. The deployment is named `M@F`, the name used by `qf build --deploy` and `qf export --deploy`. Rules may come in any order; the relative order of the `prefer` rules matters.

**`place label at s;`** fixes the initial site of the qubit exported with `@port(label)`, at the moment it is allocated. For an array, `place label[i] at s;` fixes one element; the index is a constant. Local names are never used: renaming a variable does not break the deployment. `place` does not fix the final site; to require every qubit to end where it started, use `require preserve_layout;`. The synthesizer chooses the initial site of qubits without `place`.

**`require e;`** declares a hard constraint. `e` is a boolean expression over the metrics below, with literals, comparisons, `!`, `&&` and `||`. Each constraint is evaluated in three-valued logic: true, false or unknown. A plan with a false constraint is rejected. A plan with an unknown constraint is not rejected, but the result is inconclusive (W4002) and is never accepted as a verified plan for the contract. `&&` is false if either side is false, and `||` is true if either side is true, even when the other side is unknown.

**`prefer minimize m;`** declares an objective. Objectives form a lexicographic order: the first decides; the second only breaks ties among plans equal on the first; and so on. After the contract's objectives, ties are broken by `two_qubit_gates`, `latency`, `depth`, `qubits` and `risk`, in this order, skipping those the contract already named; if a tie remains, the candidate with the smallest identifier wins. The result is therefore deterministic. Unknown values sort last.

### Metrics

| Metric | Type | Definition |
|---|---|---|
| `qubits` | integer | Largest number of sites holding state at the same time, auxiliaries included. |
| `latency` | time | Duration of the plan's critical path: preparation, operations, reconfigurations and measurements. |
| `two_qubit_gates` | integer | Native two-qubit gates, after decomposition. |
| `depth` | integer | Layers of quantum operations, with a unit duration for each operation. |
| `risk` | real | Σ −ln(1 − eᵢ) over every operation of the plan. |
| `preserve_layout` | boolean | Every qubit ends on the site where it started. |
| `gates` | integer | All native gates, after decomposition. |
| `swaps` | integer | SWAPs inserted by routing. |

Counts include the operations of both branches of every `if`. `gates` and `two_qubit_gates` count gates; measurements, `reset` and reconfigurations are not gates.

**`qubits`.** A site holds state from its first use (or from the start, if it receives a qubit in the initial map) to its last use (or to the end, if it ends with a qubit that was not discarded). Reconfiguring a coupler is not a use, and the sites touched inside an `if` are used at the position of the `if`. The measure is conservative: a site counts between two uses even if it holds |0⟩ in that interval, like the intermediate sites of a SWAP that restores the map.

**`latency`.** Computed by the schedule from the fabric's `duration` values. If the duration of any operation the plan uses is missing, the schedule uses unit steps and `latency` is unknown.

**`risk`.** eᵢ is the error probability declared with `error` in the fabric for the operation's capability. If any operation of the plan has no declared rate, `risk` is unknown: an operation without a rate is not assumed perfect. Reconfigurations count as operations of the `configure` capability, for which `error` cannot be declared; therefore `risk` is unknown for every plan that reconfigures a coupler. `risk` is a proxy under the assumption of independent errors; it is not a fidelity estimate, ignores correlations and does not count idle time. Read it together with `latency`.

**`swaps`.** Counts the SWAPs inserted by routing, before native decomposition and local simplification. The compiler knows it, but the independent verifier cannot recount it from the physical plan: `require swaps …` makes the verdict `inconclusive` ([chapter 12](12-verifier.md)).

**Types in comparisons.** A time metric is compared with a time literal (`latency <= 2us`); an integer metric, with an integer; `risk`, with a number. `preserve_layout` is the only metric that may stand alone in a `require`.

## Rules and limits

- `M` is a module and `F` a fabric of the file.
- `place` accepts only labels exported with `@port`, with a constant, in-bounds index for arrays; the site exists in the fabric; two labels do not share a site and a label is not placed twice.
- `require` and `prefer` name only the eight metrics; a `require` must be boolean; `prefer minimize preserve_layout` is not allowed.
- The free initial sites are enumerated exhaustively up to 5,040 placements per routing policy; above that, the search is heuristic and declared non-exhaustive ([chapter 11](11-synthesis-results.md)).
- `qf check` does not synthesize: it checks the deployment target (E4005), but E4001, E4003, E4004, E4006, W4002, E2001 and the contract's type errors appear only in `qf build` and in physical export.

## Diagnostics

| Code | When |
|---|---|
| [E4005](17-diagnostics.md#e4005--deploy-target-not-found) | The deployment's module or fabric does not exist. |
| [E4003](17-diagnostics.md#e4003--invalid-placement) | `place` with a label that is not exported, a non-constant index, a site that does not exist, a repeated site or label. |
| [E4004](17-diagnostics.md#e4004--unknown-contract-metric) | Unknown metric, or a boolean metric in `prefer minimize`. |
| [E1014](17-diagnostics.md#e1014--type-mismatch) | `require` without a comparison on a non-boolean metric, or an indexed metric. |
| [E4001](17-diagnostics.md#e4001--hard-constraint-violated) | A constraint is provably impossible. |
| [W4002](17-diagnostics.md#w4002--hard-constraint-not-verifiable) | A constraint could not be decided on the chosen plan. |
| [E4006](17-diagnostics.md#e4006--no-plan-found) | No plan in the explored space satisfies the constraints. |
| [E2001](17-diagnostics.md#e2001--interaction-without-viable-realization) | The fabric does not realize some operation, or does not have enough sites. |

[Chapter 11](11-synthesis-results.md) describes what each outcome means.

## Example

A Bell pair on a line of three sites, with the two qubits at the ends. The fabric declares durations and error rates for every operation the plan uses, so `latency` and `risk` are known:

<!-- file: deploy.qfhdl -->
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
    native { h, x, z, cx, swap, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration swap = 300ns;
    duration measure = 800ns;
    error h = 0.001;
    error cx = 0.01;
    error measure = 0.02;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    require risk <= 0.1;
    prefer minimize latency;
}
```

```console
$ qf build deploy.qfhdl --no-qfc
Bell@Line  best found, not proven optimal — best of all 1 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs · risk 0.0716
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ✔ risk <= 0.1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 4
  verifier    verified (15 independent checks)
```

The risk is −ln(1 − 0.001) + 3 · (−ln(1 − 0.01)) + 2 · (−ln(1 − 0.02)) ≈ 0.0716: one `h`, three `cx` and two measurements.

Without `error measure`, the risk becomes unknown, and the result inconclusive:

<!-- file: unknown-risk.qfhdl -->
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
    native { h, x, z, cx, swap, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration swap = 300ns;
    duration measure = 800ns;
    error h = 0.001;
    error cx = 0.01;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    require risk <= 0.1;
    prefer minimize latency;
}
```

```console fails
$ qf build unknown-risk.qfhdl --no-qfc
warning[W4002]: `require risk <= 0.1` cannot be verified
  --> unknown-risk.qfhdl:30:5
   |
30 |     require risk <= 0.1;
   |     ^^^^^^^^^^^^^^^^^^^^ not verifiable
   = note: `risk` is unknown for this plan (the fabric does not declare an error rate for every operation the plan uses)
   = note: the result is inconclusive and is not accepted as a verified plan for this contract
   = rule: §7.2 missing information makes the result inconclusive

Bell@Line  inconclusive — undecided: ["`risk <= 0.1`: `risk` is unknown for this plan (the fabric does not declare an error rate for every operation the plan uses)"]
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ? risk <= 0.1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 4
  verifier    inconclusive (15 independent checks)
    ✘ require risk <= 0.1: `risk` is unknown for this plan (the fabric does not declare an error rate for every operation the plan uses)
```

Contract errors are reported together, before any synthesis:

<!-- file: contract-errors.qfhdl -->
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
    native { h, cx, measure };
}

deploy Bell on Line {
    place data at 1;
    place ctrl at 7;
    require depth;
    prefer minimize fidelity;
    prefer minimize preserve_layout;
}
```

```console fails
$ qf build contract-errors.qfhdl --no-qfc
error[E4003]: `Bell` has no exported port `data`
  --> contract-errors.qfhdl:21:11
   |
21 |     place data at 1;
   |           ^^^^ unknown port label
   = note: exported ports: ctrl, target
   = rule: §7.2 `place` accepts only labels exported with `@port`

error[E4003]: site 7 does not exist in `Line`
  --> contract-errors.qfhdl:22:19
   |
22 |     place ctrl at 7;
   |                   ^ valid sites are 0 to 2

error[E1014]: `require depth;` needs a comparison
  --> contract-errors.qfhdl:23:13
   |
23 |     require depth;
   |             ^^^^^ `depth` is not boolean
   = note: for example `require depth <= …;`

error[E4004]: unknown metric `fidelity`
  --> contract-errors.qfhdl:24:21
   |
24 |     prefer minimize fidelity;
   |                     ^^^^^^^^ not a contract metric
   = note: metrics: qubits, latency, two_qubit_gates, depth, risk, preserve_layout, gates, swaps
   = rule: §7.2 contract metrics

error[E4004]: `preserve_layout` is a boolean metric and cannot be minimized
  --> contract-errors.qfhdl:25:21
   |
25 |     prefer minimize preserve_layout;
   |                     ^^^^^^^^^^^^^^^ not an objective
   = note: state it as a hard constraint: `require preserve_layout;`

the program has 5 error(s)
```

A deployment of a module that does not exist:

<!-- file: missing-module.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric Line {
    sites 2;
    connect 0 <-> 1;
    native { h, cx, measure };
}

deploy Ghz on Line {}
```

```console fails
$ qf build missing-module.qfhdl --no-qfc
error[E4005]: module `Ghz` is not declared
 --> missing-module.qfhdl:9:8
  |
9 | deploy Ghz on Line {}
  |        ^^^ unknown module
  = rule: §7.2 a deployment instantiates a module of the file

the program has 1 error(s)
```

## See also

- Tutorial, [Lesson 8 — Synthesis contracts](../../tutorial/en/08-contracts.md).
- [Chapter 11](11-synthesis-results.md): what `qf build` answers and how to read the result.

## Specification

- Manuscript, [§7.2 Synthesis Contract](../../spec/QF-HDL-v0.1-Research-Manuscript.md#72-synthesis-contract): revisions 4 and 7, normative and verifiable metrics.
- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar).
