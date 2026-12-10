# Lesson 4 — Measurement and feedback

[Contents](README.md) · Previous: [Qubits are neither copied nor lost](03-linear-ownership.md) · Next: [Unitaries, adjoints and generic modules](05-unitaries-and-generics.md)

**Goal:** use measurement results to decide what to do next, within the same program.

## The concept

On a real quantum computer, measurement happens during execution, and the classical controller can react to the result before the program ends.
This is called **classical feedback**, and it is the missing ingredient for protocols such as teleportation (lesson 6) and error correction.

In QF-HDL, a measurement result is an ordinary classical value that can appear in an `if` condition.

## The program

<!-- file: feedback.qfhdl -->
```qfhdl
// Lesson 4: measure two qubits, then act on the classical result.
// `m` is read as a little-endian integer: m == 2 means m[1] = 1 and m[0] = 0.
qfhdl 0.1;

module Feedback() -> bit {
    qubit a, b, flag;
    h a;
    h b;
    let m = measure [a, b];
    if m == 2 { x flag; }
    let result = measure flag;
    discard a;
    discard b;
    discard flag;
    return result;
}
```

Two qubits in superposition give four equally likely outcomes when measured.
The vector `m` has two bits; in a comparison it is read as a **little-endian unsigned integer**: `m[0]` is the least significant bit (manuscript §11, decision (d)).
So `m == 2` holds exactly when `m[1] = 1` and `m[0] = 0`.
When the condition holds, the program flips the `flag` qubit.

## Run it

```console
$ qf circuit feedback.qfhdl
h a;
h b;
m[0] = measure a;
m[1] = measure b;
if ([m[0], m[1]] == 2) {
    x flag;
}
result = measure flag;
discard a;
discard b;
discard flag;
effects: UAMDC
$ qf run feedback.qfhdl
outcome result  1024 shots, seed 85961500
  0      779  ██████████████████████████████            exact 0.750000
  1      245  ██████████                                exact 0.250000
note: ideal model: no noise, no timing
```

One of the four outcomes of `m` triggers the `x`, so `flag` is 1 with exact probability ¼.
The `C` effect (classical control) now appears in the effect list.

The simulator computes the exact distribution by **enumerating branches**: for every possible result of every measurement, it follows the program and adds up the probabilities.
That is how it gets 0.75 without relying on sampling.

## Exercise

Make `flag` equal 1 when the two bits of `m` are **different**.
Hint: conditions accept `||` (or) and `&&` (and).

<!-- edit: feedback.qfhdl | if m == 2 { | if m == 1 || m == 2 { -->

<details>
<summary>Answer</summary>

The bits differ when `m` is 1 (`m[0] = 1`, `m[1] = 0`) or 2.
Change the condition to `if m == 1 || m == 2 { x flag; }`:

```console
$ qf run feedback.qfhdl
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Another way is to compare the bits directly: `if m[0] != m[1] { x flag; }`.

</details>

## Summary

- Measurement results are classical values and can control gates through `if`.
- A bit vector in a comparison is read as a little-endian integer: `m[0]` is the least significant bit.
- The exact distribution of programs with feedback is obtained by branch enumeration.
