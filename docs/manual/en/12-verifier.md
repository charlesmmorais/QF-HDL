# 12. Independent verifier and verdicts

[Contents](README.md) · Previous: [Synthesis results](11-synthesis-results.md) · Next: [QFC evidence](13-qfc-evidence.md)

A plan from the synthesizer is only a candidate. The independent verifier checks it again from the physical plan, the fabric and the contract, without reusing the compiler's routing, decomposition, scheduling or metrics code, and issues a verdict. Only a plan with the verdict `verified` is a verified plan.

## Semantics

### Checks

Each check ends as `pass`, `fail` or `undecided`. In the order they appear in the report:

| Check | What it checks |
|---|---|
| `site maps` | The initial and final maps are injective and within the fabric. |
| `native operations` | Every operation is native to the fabric. |
| `connectivity` | Every two-qubit operation acts on an edge that is active at that point; only declared couplers are reconfigured. |
| `placement` | Every `place` directive is respected. |
| `register shape` | The physical register and the bits match the module. |
| `gate counts` | `two_qubit_gates`, `gates` and the number of reconfigurations, recounted. |
| `layout claim` | `preserve_layout`, recomputed from the maps. |
| `timing` | The critical path, recomputed with the fabric's durations (`latency`). |
| `schedule` | The schedule does not overlap operations on a site, and the durations match the fabric's. |
| `depth` | `depth`, recounted with unit durations. |
| `occupancy` | `qubits`, recounted. |
| `risk` | `risk`, recomputed; the sum may differ only by the order of its terms (tolerance of 10⁻¹², absolute below 1 and relative above). |
| `require …` | One check per constraint, evaluated only on the recomputed metrics. |
| `instrument equivalence` | The physical plan and the logical circuit are the same quantum instrument. |

Every metric a contract can name is recomputed, except `swaps`, and compared with the value the plan claims: a mismatch is `fail`. A metric that is unknown on both sides (for example, `risk` without error rates) is not a mismatch.

**`swaps` is unknown to the verifier.** Routing SWAPs cannot be told apart from the program's SWAPs and do not always survive native decomposition and simplification. Therefore `require swaps …` is always `undecided` in verification, even when the compiler considers it true.

**Equivalence.** Each input qubit of the module is maximally entangled with a reference qubit (Choi state), and every measurement branch is enumerated. For each logical outcome, the probability of the branch and the conditional state of the outputs and references must agree, with an absolute tolerance of 10⁻⁹, in double-precision floating point (FP64). Comparing states, not only distributions, preserves correlations with external systems. It is a numerical check under ideal operations, within resource limits; it is not a symbolic proof. Sites that do not receive a qubit start in |0⟩, as in synthesis.

### Verdicts

| Verdict | When |
|---|---|
| `verified` | Every check passes and every `require` is true. |
| `failed` | Some check fails: the plan is refuted. |
| `inconclusive` | No failure, but some check was not decided, or the synthesizer's candidate was already inconclusive. |

The verdict is separate from the quality label of [chapter 11](11-synthesis-results.md): the quality says how good the plan is among those explored; the verdict says whether it was checked.

**Consequences.**

| | `verified` | `inconclusive` | `failed` |
|---|---|---|---|
| Exit code of `qf build` | 0 | 1 | 1 |
| QFC file | written | written, with the verdict | not written |
| Physical export ([chapter 14](14-openqasm.md#physical-export)) | "verified" comment | marked NOT VERIFIED, with a `loss` entry; refused with `--require-verified` | refused |

In the text output of `qf build`, the `verifier` line gives the verdict and the number of checks, followed by each check that did not pass. In JSON, the `verification` object (schema `qf.verify.v1`) has `verdict`, `checks` (name, status and detail), `recomputed` (the recomputed metrics: `qubits`, `two_qubit_gates`, `gates`, `configures`, `depth`, `latency`, `risk`, `preserve_layout`), `requirements`, `assumptions` and `method`.

## Rules and limits

- The equivalence check simulates a register with every site of the plan (or every logical qubit, whichever is larger) plus one reference per input qubit. Above 20 qubits in that register, or 4,096 measurement branches, it is `undecided` and the verdict is `inconclusive`, never `verified`.
- Only the chosen plan is verified; the alternatives and the Pareto set are not.
- The model is ideal: the verifier neither estimates fidelity nor considers noise.

## Diagnostics

The verifier does not emit catalog diagnostics; its result is the report. Constraints already undecided in synthesis produce [W4002](17-diagnostics.md#w4002--hard-constraint-not-verifiable).

## Example

The deployment of [chapter 10](10-deployments-and-contracts.md), with `require swaps <= 1`. The synthesizer knows the plan uses no SWAPs, but the verifier cannot recount them:

<!-- file: swaps.qfhdl -->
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
    require swaps <= 1;
    prefer minimize latency;
}
```

```console fails
$ qf build swaps.qfhdl --no-qfc
Bell@Line  best found, not proven optimal — best of all 1 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs · risk 0.0716
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ✔ swaps <= 1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 3
  verifier    inconclusive (15 independent checks)
    ✘ require swaps <= 1: `swaps` is unknown for this plan (routing SWAPs cannot be attributed from the physical plan alone)
```

The constraint appears with ✔ on the `require` line, which shows the synthesizer's evaluation, and, in the list of checks that did not pass (marked with ✘), with the reason it was not decided; the verdict is `inconclusive` and the exit code is 1.

## See also

- Tutorial, [Lesson 8 — Synthesis contracts](../../tutorial/en/08-contracts.md).
- [Chapter 13](13-qfc-evidence.md): how the verdict is recorded.

## Specification

- Manuscript, [§7.4 Adaptive Synthesis Engine and state-aware analysis](../../spec/QF-HDL-v0.1-Research-Manuscript.md#74-adaptive-synthesis-engine-and-state-aware-analysis): revisions 5 and 7, verifier limits and independence.
- Manuscript, [§12.4 Compilation evidence](../../spec/QF-HDL-v0.1-Research-Manuscript.md#124-compilation-evidence).
