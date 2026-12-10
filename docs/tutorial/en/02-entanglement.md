# Lesson 2 — Entanglement

[Contents](README.md) · Previous: [The first qubit](01-first-qubit.md) · Next: [Qubits are neither copied nor lost](03-linear-ownership.md)

**Goal:** create the Bell pair, the simplest entangled state, and see its correlations.

## The concept

Two qubits have four basis states: |00⟩, |01⟩, |10⟩ and |11⟩.
The `cx` gate (controlled NOT) flips the second qubit, the **target**, when the first one, the **control**, is 1.

Applying `h` to the first qubit and then `cx` gives the **Bell state** (|00⟩ + |11⟩)/√2.
Each qubit alone looks like a fair coin, but the two results always agree.
This state cannot be written as "one state for the first qubit and another for the second": the qubits are **entangled**.

## The program

<!-- file: bell.qfhdl -->
```qfhdl
// Lesson 2: a Bell pair. The two bits always agree.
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
```

What is new:

- `bit[2]` is a vector of two bits.
- `measure [a, b]` measures both qubits and produces a vector: `result[0]` comes from `a` and `result[1]` from `b`.

## Run it

```console
$ qf circuit bell.qfhdl
h a;
cx a, b;
result[0] = measure a;
result[1] = measure b;
discard a;
discard b;
effects: UAMD
$ qf run bell.qfhdl
outcome result[0] result[1]  1024 shots, seed 85961500
  00      511  ████████████████████                      exact 0.500000
  11      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

The outcomes `01` and `10` do not appear: their exact probability is zero, and the simulator leaves impossible outcomes out.
In the `outcome` column, the bits appear in declaration order: `result[0]` first, then `result[1]`.

> **Why is this not just classical correlation?** Two coins rigged to land the same way would also give 00 and 11.
> The difference shows up when measuring in other bases: the Bell pair's correlations violate Bell's inequality, which no model of coins agreed in advance can do.
> Lesson 6 uses exactly this property to teleport a state.

## Exercise

Add `x b;` right after `cx a, b;`.
What outcomes do you expect now?

<!-- edit: bell.qfhdl | cx a, b; | cx a, b;\n    x b; -->

<details>
<summary>Answer</summary>

The `x` flips `b` after entangling, so the two bits are now always **different**: this is another Bell state, (|01⟩ + |10⟩)/√2.

```console
$ qf run bell.qfhdl
outcome result[0] result[1]  1024 shots, seed 85961500
  01      511  ████████████████████                      exact 0.500000
  10      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

</details>

## Summary

- `cx` flips the target when the control is 1.
- `h` followed by `cx` creates a Bell pair: random outcomes that always agree.
- `measure [a, b]` produces a bit vector.
