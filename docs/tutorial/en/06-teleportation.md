# Lesson 6 — Teleportation

[Contents](README.md) · Previous: [Unitaries, adjoints and generic modules](05-unitaries-and-generics.md) · Next: [Fabrics](07-fabrics.md)

**Goal:** combine everything so far — superposition, entanglement, measurement and feedback — in the teleportation protocol, and package it as a module that other modules call.

## The concept

Teleportation transfers the state of one qubit to another using a Bell pair and two classical bits.
No qubit travels, and the state is not copied: the original is destroyed by measurement, as no-cloning requires.

1. `a` and `b` form a Bell pair. Picture `b` in a distant lab.
2. The source qubit, `src`, interacts with `a`, and both are measured, producing two bits.
3. The bits are sent over a classical channel. Depending on their values, `x` and/or `z` is applied to `b`.
4. `b` is now exactly in the state `src` had at the start.

## The program

The protocol lives in its own module, `Teleport`, so any other module can call it. Its signature states what happens to ownership:

- `in qubit src`: the caller hands the source qubit over; the module consumes it.
- `-> qubit`: the module hands a new qubit back, the one now holding the state.

To have something to teleport, `Main` prepares `msg` in the state ry(0.7)|0⟩ = cos(0.35)|0⟩ + sin(0.35)|1⟩, calls `Teleport` and binds the result with `let far = Teleport(msg);`.

<!-- file: teleport.qfhdl -->
```qfhdl
// Lesson 6: a reusable teleportation module, called from `Main` with the state ry(0.7)|0>.
qfhdl 0.1;

module Teleport(in qubit src) -> qubit {
    qubit a, b;
    h a;
    cx a, b;
    cx src, a;
    h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    discard src;
    discard a;
    return b;
}

module Main() -> bit {
    qubit msg;
    ry(0.7) msg;
    let far = Teleport(msg);
    let result = measure far;
    discard far;
    return result;
}
```

The file declares two modules, so tell `qf run` which one to run:

```console
$ qf run teleport.qfhdl --module Main
outcome result  1024 shots, seed 85961500
  0      922  ████████████████████████████████████      exact 0.882421
  1      102  ████                                      exact 0.117579
note: ideal model: no noise, no timing
```

If teleportation worked, measuring `far` gives 1 with probability sin²(0.35) ≈ 0.117579, exactly the value the simulator computed.
The result is **exact**: the simulator enumerated the four branches of (`mz`, `mx`) and added up the probabilities.
Calls are expanded during elaboration, so `Main` runs the protocol as if it had been written inline.

## Ownership across the call

`far` belongs to `Main` now: like any qubit, it must be closed with `discard` (or handed on with `return`), otherwise `qf check` reports E1005, as in lesson 3.
And `msg` no longer exists: the call consumed it. Add `h msg;` right after the call:

<!-- edit: teleport.qfhdl | let far = Teleport(msg); | let far = Teleport(msg);\n    h msg; -->

```console fails
$ qf check teleport.qfhdl
error[E1001]: use of qubit `msg` after it was transferred with `in`
  --> teleport.qfhdl:23:7
   |
22 |     let far = Teleport(msg);
   |     ------------------------ transferred with `in` here
23 |     h msg;
   |       ^^^ used here
   = note: qubit references are linear: after discard, transfer or return the capability no longer exists
   = rule: §6.2 linear ownership

failed: 1 error(s), 0 warning(s); 2 callable(s), 0 fabric(s), 0 deployment(s)
```

The error points at the call that took ownership: after `Teleport(msg)`, the state lives only in `far`.
Remove the line `h msg;` before the exercise.

<!-- edit: teleport.qfhdl |     h msg;\n |  -->

## Exercise

The test above has a weakness: it only measures `far` in the computational (Z) basis, which is blind to **phase**.
Let us measure in the X basis instead, by applying `h far;` before the measurement.

**Part 1.** Add `h far;` on the line before `let result = measure far;`.

<!-- edit: teleport.qfhdl | let result = measure far; | h far;\n    let result = measure far; -->

<details>
<summary>Answer to part 1</summary>

In the X basis, the state ry(0.7)|0⟩ gives 0 with probability (1 + sin 0.7)/2 ≈ 0.822109:

```console
$ qf run teleport.qfhdl --module Main
outcome result  1024 shots, seed 85961500
  0      860  ██████████████████████████████████        exact 0.822109
  1      164  ██████                                    exact 0.177891
note: ideal model: no noise, no timing
```

</details>

**Part 2.** Now delete the phase correction, the line `if mz == 1 { z b; }` in `Teleport`.
In the Z basis this correction made no difference at all (try it!). What about the X basis?

<!-- edit: teleport.qfhdl |     if mz == 1 { z b; }\n |  -->

<details>
<summary>Answer to part 2</summary>

Without the correction, half of the branches deliver the state with the wrong phase, and the mixture of both cases is a fair coin:

```console
$ qf run teleport.qfhdl --module Main
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

The moral: **a single basis test does not validate a quantum protocol.**
That is why the manuscript (§14.1) tests teleportation with six reference states (±X, ±Y, ±Z) and with an entangled input.

</details>

## Summary

- Teleportation uses a Bell pair, two measurements and classical feedback.
- A module with a result is called with `let`: an `in` argument is consumed, and the caller owns the returned qubit.
- The `z` correction repairs the phase; it is invisible in the Z basis but essential.
- Validating a protocol requires testing in more than one basis.
