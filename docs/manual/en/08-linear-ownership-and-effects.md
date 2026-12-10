# 8. Linear ownership and effects

[Contents](README.md) · Previous: [Measurement and control](07-measurement-and-control.md) · Next: [Fabrics](09-fabrics.md)

Qubit references are **linear**: each qubit has exactly one owner, cannot be duplicated and cannot be abandoned. Classical values, by contrast, may be copied freely. Each statement also has a set of **effects**, which bounds where it may appear.

## Ownership rules

Each rule below is checked during elaboration; the right-hand column gives the diagnostic for its violation.

| # | Rule | Violation |
|---|---|---|
| 1 | `qubit q;` creates a qubit in \|0⟩, owned by the block that declares it. | — |
| 2 | Every qubit must be ended before the end of its block, by `discard` or by `return`. | [E1005](17-diagnostics.md#e1005--qubit-never-released) |
| 3 | After `discard`, `return` or transfer to an `in` parameter, the name no longer designates the qubit. | [E1001](17-diagnostics.md#e1001--incompatible-uses-of-a-linear-qubit-reference) |
| 4 | The operands of one operation are distinct qubits (`cx q, q` is invalid), including the arguments of a call. | [E1002](17-diagnostics.md#e1002--aliased-operands) |
| 5 | `measure` and `reset` do not end the qubit. | — |
| 6 | The branches of a run-time `if` end with the same live qubits. | [E1004](17-diagnostics.md#e1004--branches-leave-different-resources) |
| 7 | The statements of `parallel` act on disjoint qubits. | [E1006](17-diagnostics.md#e1006--overlapping-resources-in-parallel) |
| 8 | An `in` parameter is ended by the callee; an `inout` parameter returns alive to the caller. | [E1005](17-diagnostics.md#e1005--qubit-never-released), [E1001](17-diagnostics.md#e1001--incompatible-uses-of-a-linear-qubit-reference) |
| 9 | A `qubit` result belongs to the scope that receives it with `let` and must be ended; ignoring it in a call used as a statement loses it. | [E1005](17-diagnostics.md#e1005--qubit-never-released) |
| 10 | When a module returns the qubit it received with `in`, only the name bound to the result designates it. | [E1001](17-diagnostics.md#e1001--incompatible-uses-of-a-linear-qubit-reference) |

Why rule 2 is an error and not an implicit discard: an entangled qubit that disappears without a record changes the joint state of the others. Diagnostic E1005 carries the suggested fix (`discard`), marked as not verified: it removes the error, but the compiler does not know whether it expresses the author's intent.

## Effects

Each statement has effects; the effects of a module are the union of those of its statements and are shown by `qf circuit`, on the `effects:` line.

| Letter | API name | Meaning | Produced by |
|---|---|---|---|
| U | `unitary` | Unitary evolution | gates, calls to `unitary` blocks |
| A | `allocate` | Allocation/preparation | `qubit` |
| M | `measure` | Measurement | `measure` |
| D | `discard_or_reset` | Discard or reset | `discard`, `reset` |
| C | `classical_control_or_wait` | Classical control or wait | `if` on measurement results |
| Q | `quantum_communication` | Pair distribution or quantum transfer | reserved; no core statement |
| R | `reconfigure` | Reconfiguration | reserved; no core statement |
| O | `simulator_observe` | Simulator-only observation | reserved; no core statement |

A `unitary` block admits only U ([chapter 5](05-unitaries-and-adjoint.md)). Amplitude observation (O) will be admitted only in simulators; on a physical device it is error [E3001](17-diagnostics.md#e3001--amplitude-inspection-on-a-physical-device).

## Limits of the formalization

The rules above are the prose specification of the manuscript's judgment Γc; Δ ⊢ stmt ⇒ Δ′ ! ε. The inference rules of each statement have not been formalized yet and there is no soundness theorem; the reference implementation is tested against the manuscript's cases, which does not replace the proof.

## Example

A module that respects every rule:

<!-- file: ownership.qfhdl -->
```qfhdl
qfhdl 0.1;

module PassThrough(in qubit q) -> qubit {
    h q;
    return q;
}

module Owner() -> bit {
    qubit a, b;
    let c = PassThrough(a);
    cx c, b;
    let m = measure [c, b];
    discard c;
    reset b;
    discard b;
    return m[0];
}
```

```console
$ qf circuit ownership.qfhdl --module Owner
h a;
cx a, b;
m[0] = measure a;
m[1] = measure b;
discard a;
reset b;
discard b;
effects: UAMD
```

The circuit names each qubit after the allocation that created it (`a`), not after the binding that designates it at that point (`c`).

The same module with three violations: the transferred name reused, repeated operands and a forgotten qubit:

<!-- file: ownership-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module PassThrough(in qubit q) -> qubit {
    h q;
    return q;
}

module Owner() -> bit {
    qubit a, b;
    let c = PassThrough(a);
    cx a, b;
    cx c, c;
    let m = measure c;
    discard c;
    return m;
}
```

```console fails
$ qf check ownership-errors.qfhdl
error[E1005]: qubit `b` is never released
  --> ownership-errors.qfhdl:9:14
   |
 9 |     qubit a, b;
   |              ^ allocated here
16 | }
   | - scope ends while it is still alive
   = note: ancillas must be closed explicitly with `discard` (or transferred with `return`)
   = rule: §6.2 linear ownership; §11
   = help (not verified): add `discard b;` before the end of the scope

error[E1001]: use of `a` after it was transferred with `in`
  --> ownership-errors.qfhdl:11:8
   |
10 |     let c = PassThrough(a);
   |     ----------------------- transferred here; the call's result now owns the qubit
11 |     cx a, b;
   |        ^ used here
   = note: qubit references are linear: use the name bound to the call's result instead
   = rule: §6.2 linear ownership

error[E1002]: qubit `a` is used twice in one `cx`
  --> ownership-errors.qfhdl:12:11
   |
12 |     cx c, c;
   |        - first use
12 |     cx c, c;
   |           ^ second use
   = note: operands of one operation must be distinct, e.g. control and target of `cx`
   = rule: §6.2 aliasing

failed: 3 error(s), 0 warning(s); 2 callable(s), 0 fabric(s), 0 deployment(s)
```

For each code, `qf explain` gives the catalog explanation:

```console
$ qf explain E1001
E1001 — incompatible uses of a linear qubit reference
§6.2

A qubit was used after its capability ended (discard, transfer with `in`, or return), or consumed twice. Qubit references are linear: they cannot be duplicated or used after transfer. After `let r = M(q);` with `in` parameter, `q` is consumed even when `M` returns that same qubit: only `r` names it.
```

## See also

- [Diagnostics](17-diagnostics.md) for the complete catalog.
- Tutorial, [Lesson 3 — Linear ownership](../../tutorial/en/03-linear-ownership.md).

## Specification

- Manuscript, [§6.2 Linear ownership](../../spec/QF-HDL-v0.1-Research-Manuscript.md#62-linear-ownership): judgment, effects, diagnostics and formal scope (revision 5).
- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): `in`, `inout` and call results (revision 6).
