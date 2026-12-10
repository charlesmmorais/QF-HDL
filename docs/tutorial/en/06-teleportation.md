# Lesson 6 — Teleportation

[Contents](README.md) · Previous: [Unitaries, adjoints and generic modules](05-unitaries-and-generics.md) · Next: [Fabrics](07-fabrics.md)

**Goal:** combine everything so far — superposition, entanglement, measurement and feedback — in the teleportation protocol.

## The concept

Teleportation transfers the state of one qubit to another using a Bell pair and two classical bits.
No qubit travels, and the state is not copied: the original is destroyed by measurement, as no-cloning requires.

1. `a` and `b` form a Bell pair. Picture `b` in a distant lab.
2. The source qubit, `src`, interacts with `a`, and both are measured, producing two bits.
3. The bits are sent over a classical channel. Depending on their values, `x` and/or `z` is applied to `b`.
4. `b` is now exactly in the state `src` had at the start.

## The program

To have something to teleport, the program prepares `src` in the state ry(0.7)|0⟩ = cos(0.35)|0⟩ + sin(0.35)|1⟩.

<!-- file: teleport.qfhdl -->
```qfhdl
// Lesson 6: teleport the state ry(0.7)|0> from `src` to `b`, then measure `b`.
qfhdl 0.1;

module Teleport() -> bit {
    qubit src, a, b;
    ry(0.7) src;
    h a;
    cx a, b;
    cx src, a;
    h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    let result = measure b;
    discard src;
    discard a;
    discard b;
    return result;
}
```

```console
$ qf run teleport.qfhdl
outcome result  1024 shots, seed 85961500
  0      922  ████████████████████████████████████      exact 0.882421
  1      102  ████                                      exact 0.117579
note: ideal model: no noise, no timing
```

If teleportation worked, measuring `b` gives 1 with probability sin²(0.35) ≈ 0.117579, exactly the value the simulator computed.
The result is **exact**: the simulator enumerated the four branches of (`mz`, `mx`) and added up the probabilities.

## Exercise

The test above has a weakness: it only measures `b` in the computational (Z) basis, which is blind to **phase**.
Let us measure in the X basis instead, by applying `h b;` before the measurement.

**Part 1.** Add `h b;` on the line before `let result = measure b;`.

<!-- edit: teleport.qfhdl | let result = measure b; | h b;\n    let result = measure b; -->

<details>
<summary>Answer to part 1</summary>

In the X basis, the state ry(0.7)|0⟩ gives 0 with probability (1 + sin 0.7)/2 ≈ 0.822109:

```console
$ qf run teleport.qfhdl
outcome result  1024 shots, seed 85961500
  0      860  ██████████████████████████████████        exact 0.822109
  1      164  ██████                                    exact 0.177891
note: ideal model: no noise, no timing
```

</details>

**Part 2.** Now delete the phase correction, the line `if mz == 1 { z b; }`.
In the Z basis this correction made no difference at all (try it!). What about the X basis?

<!-- edit: teleport.qfhdl |     if mz == 1 { z b; }\n |  -->

<details>
<summary>Answer to part 2</summary>

Without the correction, half of the branches deliver the state with the wrong phase, and the mixture of both cases is a fair coin:

```console
$ qf run teleport.qfhdl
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
- The `z` correction repairs the phase; it is invisible in the Z basis but essential.
- Validating a protocol requires testing in more than one basis.
