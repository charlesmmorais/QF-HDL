# QF-HDL tutorial — from zero to verified architecture

[Português](../pt-BR/README.md) · [Overview](../README.md)

This track starts at the first qubit and ends with you comparing quantum architectures and reading the evidence the compiler produces to justify each decision.
Each lesson is short, comes with a complete program and shows the real output of the `qf` tool.

**This tutorial is tested.** Every command below is run by the project's test suite (`crates/qf-cli/tests/tutorial.rs`), and the output shown in the text must be identical to the real output.
If the tool changes, the test fails until the tutorial is updated.

## Who it is for

- **Students** of computing, physics or engineering who have seen vectors and matrices. No quantum mechanics is required: concepts are introduced as they appear.
- **Researchers and lecturers** evaluating the language. Lessons 7 to 10 cover what sets QF-HDL apart: fabrics, synthesis contracts and reproducible evidence.

## The track

| # | Lesson | You will learn |
|---|---|---|
| 0 | [Setup](00-setup.md) | Install `qf` and check the installation. |
| 1 | [The first qubit](01-first-qubit.md) | Superposition, measurement, `qf run`, seeds and exact probabilities. |
| 2 | [Entanglement](02-entanglement.md) | The Bell pair, `cx` and correlations. |
| 3 | [Qubits are neither copied nor lost](03-linear-ownership.md) | Linear ownership, `discard` and how to read a diagnostic. |
| 4 | [Measurement and feedback](04-measurement-and-feedback.md) | Classical bits, bit vectors and `if`. |
| 5 | [Unitaries, adjoints and generic modules](05-unitaries-and-generics.md) | `unitary`, `adjoint`, `for` and parameters such as `N`. |
| 6 | [Teleportation](06-teleportation.md) | The full protocol as a reusable module, and why the phase correction matters. |
| 7 | [Fabrics: hardware enters the picture](07-fabrics.md) | `fabric`, `deploy`, routing and the exact oracle. |
| 8 | [Synthesis contracts](08-contracts.md) | `require`, `prefer`, reconfiguration and what happens when no plan exists. |
| 9 | [Evidence and reproducibility](09-evidence.md) | The QFC file, integrity checks and reproduction from source. |
| 10 | [Architecture design](10-architecture.md) | Co-design of algorithm and fabric; export to OpenQASM 3. |

Allow 15 to 30 minutes per lesson.
Lessons 0 to 6 cover the language and the physics; lessons 7 to 10 cover compilation for hardware.

## How to study

The programs are in [`docs/tutorial/programs/`](../programs/).
Open a terminal in that folder and type each lesson's commands: everything after `$` is what you type, and the rest is the tool's answer.
The exercises ask for small changes to the files; to start over, restore them with `git checkout -- docs/tutorial/programs`.

To go beyond the tutorial, look up exact rules in the [reference manual](../../manual/en/README.md); the normative specification is the [manuscript](../../spec/QF-HDL-v0.1-Research-Manuscript.md).
The lessons cite the corresponding sections (for example, §6.2).
