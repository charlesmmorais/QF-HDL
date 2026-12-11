# 15. Implementation limits

[Contents](README.md) · Previous: [OpenQASM](14-openqasm.md) · Next: [CLI](16-cli.md)

The reference implementation imposes resource limits so that no input, however small, exhausts time or memory in the checker, the language server or the MCP server. A limit that is reached never produces a silently wrong result: it produces an error, or a result declared non-exhaustive or inconclusive.

## Limits

### Language and elaboration

| Resource | Limit | When exceeded |
|---|---|---|
| Elements of an array (`qubit r[n]`, `bit[n]`) | 4,096 | Error [E1010](17-diagnostics.md#e1010--constant-expression-required). |
| Elaboration steps: statements, loop iterations and operations emitted, after unrolling loops and inlining calls | 1,048,576 (2²⁰) | Error [E1020](17-diagnostics.md#e1020--elaboration-limit-exceeded); elaboration stops. |
| Sites of a fabric | 1 to 4,096 | Error [E2003](17-diagnostics.md#e2003--invalid-fabric-declaration). |
| Times | integer picoseconds | Error E2003 in a fabric; a time literal that is not an integer number of picoseconds makes the constraint that uses it unknown. |

### Synthesis and verification

| Resource | Limit | When exceeded |
|---|---|---|
| Initial placements per policy | 5,040 | Heuristic placements; the exploration is declared non-exhaustive ([chapter 11](11-synthesis-results.md)). |
| Reported Pareto set | 32 candidates | The others are not reported. |
| Register of the equivalence check | 20 qubits | Check `undecided`; verdict `inconclusive` ([chapter 12](12-verifier.md)). |
| Measurement branches in the equivalence check | 4,096 | Likewise. |
| Equivalence tolerance | 10⁻⁹ absolute, FP64 | A larger difference is `failed`. |

### Simulation (`qf run`)

| Resource | Limit | When exceeded |
|---|---|---|
| Memory of simultaneous states | 2 GiB: state vector up to 27 qubits; density matrix up to 13 | Error. |
| Shots (`--shots`) | 10,000,000 | Error. |
| Enumerated measurement branches | 65,536, or fewer if memory does not allow | Each shot is simulated separately (trajectories). |

### Tools

| Resource | Limit | When exceeded |
|---|---|---|
| Register imported from OpenQASM | 65,536 elements | Import error. |
| Nested `gate` definitions on import | 64 levels | Import error. |
| `qf oracle` | 1 to 8 qubits; 2,000,000 visited states | Error. |
| Integers in a QFC | ±(2⁵³ − 1) | The file is rejected. |

## Diagnostics

| Code | When |
|---|---|
| [E1010](17-diagnostics.md#e1010--constant-expression-required) | An array exceeds 4,096 elements. |
| [E1020](17-diagnostics.md#e1020--elaboration-limit-exceeded) | Elaboration exceeds 2²⁰ steps. |
| [E2003](17-diagnostics.md#e2003--invalid-fabric-declaration) | `sites` outside 1 to 4,096. |

The other limits are reported as tool errors (`error: …`, exit code 1) or as inconclusive results, not as catalog diagnostics.

## Example

Two nested loops of 1,024 iterations exceed the elaboration limit, although the source has only a few lines. The error points at where the limit was reached:

<!-- file: limit.qfhdl -->
```qfhdl
qfhdl 0.1;

module Spin(inout qubit q) {
    for i in 0..1024 {
        for j in 0..1024 {
            x q;
        }
    }
}
```

```console fails
$ qf check limit.qfhdl
error[E1020]: elaboration exceeds its limit of 1048576 steps (statements, loop iterations and operations, after unrolling loops and inlining calls)
 --> limit.qfhdl:5:9
  |
5 |         for j in 0..1024 {
  |         ^^^^^^^^^^^^^^^^^^ the limit is reached here

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

The simulation limits:

<!-- file: wide.qfhdl -->
```qfhdl
qfhdl 0.1;

module Wide() -> bit {
    qubit r[28];
    h r[0];
    let m = measure r[0];
    discard r;
    return m;
}
```

```console fails
$ qf run wide.qfhdl
error: simulation: StateVector for 28 qubits needs 4294967296 bytes; budget is 2147483648 bytes
$ qf run wide.qfhdl --shots 20000000
error: simulation: invalid configuration: 20000000 shots exceed the budget of 10000000
```

## See also

- [Chapter 12](12-verifier.md) for the effect of the verifier's limits on the verdict.

## Specification

- Manuscript, [§7.4 Adaptive Synthesis Engine and state-aware analysis](../../spec/QF-HDL-v0.1-Research-Manuscript.md#74-adaptive-synthesis-engine-and-state-aware-analysis): revision 5, verifier limits.
- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): revision 7, elaboration limit.
- Manuscript, [§12.2 Backends and real efficiency](../../spec/QF-HDL-v0.1-Research-Manuscript.md#122-backends-and-real-efficiency).
