# Lesson 1 — The first qubit

[Contents](README.md) · Previous: [Setup](00-setup.md) · Next: [Entanglement](02-entanglement.md)

**Goal:** write, run and understand a one-qubit program.

## The concept

A classical bit is 0 or 1.
A **qubit** has a state that can be a combination of both, written α|0⟩ + β|1⟩, where α and β are complex numbers with |α|² + |β|² = 1.
When the qubit is **measured**, the result is 0 with probability |α|² and 1 with probability |β|², and the state stops being a combination.

The Hadamard gate, `h`, takes |0⟩ to (|0⟩ + |1⟩)/√2, an equal **superposition**.
Measuring that state is like tossing a fair coin.

## The program

<!-- file: coin.qfhdl -->
```qfhdl
// Lesson 1: a quantum coin. H puts |0> into an equal superposition.
qfhdl 0.1;

module Coin() -> bit {
    qubit q;
    h q;
    let result = measure q;
    discard q;
    return result;
}
```

Line by line:

- `qfhdl 0.1;` declares the language version. Every file starts this way.
- `module Coin() -> bit` declares a module with no parameters that returns one classical bit.
- `qubit q;` allocates a qubit. In QF-HDL, every new qubit starts in |0⟩.
- `h q;` applies the Hadamard gate.
- `let result = measure q;` measures the qubit and stores the result in an immutable bit.
- `discard q;` releases the qubit. Lesson 3 explains why this is required.
- `return result;` returns the bit.

## Run it

```console
$ qf run coin.qfhdl
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

`qf run` does two different things, and it is worth keeping them apart:

- **The exact distribution** (`exact 0.500000`): the simulator computes the probability of each outcome directly from the quantum state. For this program, ½ and ½.
- **Sampling** (`511` and `513`): the simulator repeats the program 1024 times (*shots*) and counts the outcomes, as an experiment would. The counts fluctuate around 512, like a real coin.

The final note says the simulation is ideal: no noise and no physical time.
Lessons 7 to 10 add a hardware model.

## Seeds and reproducibility

Sampling uses a pseudo-random generator with a **seed**.
With the same seed the result is always the same, which makes an experiment reproducible.
Change the number of shots and the seed:

```console
$ qf run coin.qfhdl --shots 10 --seed 3
outcome result  10 shots, seed 3
  0        7  ████████████████████████████              exact 0.500000
  1        3  ████████████                              exact 0.500000
note: ideal model: no noise, no timing
```

With only 10 shots, 7 against 3 is perfectly normal for a fair coin.
That is why the exact probability and the counts are shown side by side: never judge a quantum program by a handful of samples.

## The circuit

`qf circuit` shows the logical circuit the compiler extracted from the module:

```console
$ qf circuit coin.qfhdl
h q;
result = measure q;
discard q;
effects: UAMD
```

The last line lists the module's **effects**, one letter per kind of operation it performs: `U` unitary evolution (gates), `A` allocation, `M` measurement and `D` discard.
The compiler checks effects; for example, a `unitary` block cannot measure (lesson 5).

## Exercise

Replace `h q;` with `x q;` in `coin.qfhdl`.
The `x` gate is the quantum NOT: it takes |0⟩ to |1⟩.
What distribution do you expect?

<!-- edit: coin.qfhdl | h q; | x q; -->

<details>
<summary>Answer</summary>

The result is now always 1: the state |1⟩ is not a superposition.

```console
$ qf run coin.qfhdl
outcome result  1024 shots, seed 85961500
  1     1024  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

</details>

## Summary

- Every qubit starts in |0⟩; `h` creates an equal superposition; `measure` produces a bit.
- `qf run` shows the exact distribution and a reproducible sample (`--shots`, `--seed`).
- `qf circuit` shows the logical circuit and its effects.
