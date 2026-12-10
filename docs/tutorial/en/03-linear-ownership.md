# Lesson 3 — Qubits are neither copied nor lost

[Contents](README.md) · Previous: [Entanglement](02-entanglement.md) · Next: [Measurement and feedback](04-measurement-and-feedback.md)

**Goal:** understand the linear ownership rule and learn to read a compiler diagnostic.

## The concept

Physics imposes two constraints that classical languages do not have:

- **No cloning:** no operation can copy an unknown quantum state.
- **Forgetting has consequences:** a qubit entangled with others cannot just vanish; what happens to it affects the joint state.

QF-HDL turns these constraints into a rule checked by the compiler, **linear ownership** (manuscript §6.2): every qubit reference has exactly one owner.
Every allocated qubit must end in one of two ways: released with `discard` or handed back to the caller with `return`.
After that, the reference no longer exists.

## A forgotten qubit

The following program has a deliberate error:

<!-- file: leak.qfhdl -->
```qfhdl
// Lesson 3: this program has an ownership error on purpose.
qfhdl 0.1;

module Leak() -> bit {
    qubit a, b;
    h a;
    cx a, b;
    let result = measure a;
    discard a;
    return result;
}
```

```console fails
$ qf check leak.qfhdl
error[E1005]: qubit `b` is never released
  --> leak.qfhdl:5:14
   |
 5 |     qubit a, b;
   |              ^ allocated here
11 | }
   | - scope ends while it is still alive
   = note: ancillas must be closed explicitly with `discard` (or transferred with `return`)
   = rule: §6.2 linear ownership; §11
   = help (not verified): add `discard b;` before the end of the scope

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

How to read a diagnostic:

- **`error[E1005]`** is the problem's stable code. `E0xxx` codes are syntax, `E1xxx` ownership and types, `E2xxx` fabrics and `E4xxx` synthesis contracts.
- **`--> leak.qfhdl:5:14`** is the location: file, line 5, column 14.
- **The marked snippets** show where the qubit was born and where its scope ends while it is still alive.
- **`rule`** points to the section of the specification that defines the rule.
- **`help (not verified)`** is a suggested fix. The *not verified* mark is honest: the suggestion fixes this error, but the compiler does not guarantee it expresses what you meant.

For a longer explanation of any code, use `qf explain`:

```console
$ qf explain E1005
E1005 — qubit never released
§6.2 (rev. 4)

A qubit reaches the end of its scope alive without `discard` or `return`. Ancillas must be closed explicitly; dropping them silently could affect the joint state. The same holds for a qubit returned by a call: bind it with `let` and release it, never drop it with a bare call statement.
```

## A qubit used after release

<!-- file: reuse.qfhdl -->
```qfhdl
// Lesson 3: a discarded qubit cannot be used again.
qfhdl 0.1;

module Reuse() -> bit {
    qubit q;
    let result = measure q;
    discard q;
    h q;
    return result;
}
```

```console fails
$ qf check reuse.qfhdl
error[E1001]: use of qubit `q` after it was discarded
 --> reuse.qfhdl:8:7
  |
7 |     discard q;
  |     ---------- discarded here
8 |     h q;
  |       ^ used here
  = note: qubit references are linear: after discard, transfer or return the capability no longer exists
  = rule: §6.2 linear ownership

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Note that measuring does **not** consume the qubit: after `measure q`, the reference is still valid (the qubit still exists, now in a basis state).
What ends the reference is `discard`.

## Exercise

Fix `leak.qfhdl` following the compiler's suggestion and check the result.

<!-- edit: leak.qfhdl | discard a; | discard a;\n    discard b; -->

<details>
<summary>Answer</summary>

Add `discard b;` after `discard a;`:

```console
$ qf check leak.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Discarding `b` without measuring it is allowed: the decision is now explicit in the code instead of happening by accident.

</details>

## Summary

- Every qubit has a single owner and must end with `discard` or `return` (E1005).
- After `discard`, the reference no longer exists (E1001). Measuring does not end the reference.
- Diagnostics carry a code, a location, the specification rule and sometimes a suggestion marked as not verified.
- `qf explain CODE` explains any diagnostic; `qf explain` with no argument lists them all.
