# Lesson 9 — Evidence and reproducibility

[Contents](README.md) · Previous: [Synthesis contracts](08-contracts.md) · Next: [Architecture design](10-architecture.md)

**Goal:** record the result of a compilation in an evidence file, check its integrity and reproduce it from the source code.

## The concept

A scientific result must be checkable by someone else.
For a compiler, that means answering two questions:

1. **Is this file really what the compiler produced?** (integrity)
2. **If I compile the same source, do I get the same result?** (reproducibility)

QF-HDL answers with the **QFC** (manuscript §7.3), a JSON file that records everything the compilation decided and on what basis: the hashes of the source, the fabric and the IR, the tool version, the full plan, the initial and final maps, the metrics, the quality label, the verifier's checks and the options used.
The name recalls an FPGA *bitstream*, the configuration written to the chip, but this one is a **virtual** configuration.

The QFC is **sealed**: the document is put into canonical form (JCS, RFC 8785), and the SHA-256 of that form is recorded in the file itself.
Any change, even a single digit, changes the hash.

## Record the evidence

Without `--no-qfc`, `qf build` writes the QFC next to the source:

```console
$ qf build contract.qfhdl
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap+couplers
  placement   a→0  b→3
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 8   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (12 independent checks)
  wrote       contract.qfc  sha-256 82afdb7ed9692461…
```

Open `contract.qfc` in an editor and look for the `plan`, `quality` and `verification` sections.
Times appear as **integer picoseconds** (`1250000` = 1.25 µs): QF-HDL keeps floating-point numbers out of the evidence, so that the same plan always produces the same bytes, on any machine.

## Check integrity

```console
$ qf verify contract.qfc
ok: contract.qfc is intact
  deploy      Bell@AdaptiveLine
  built by    qf-hdl 0.1.0
  verifier    verified
  sha-256     82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
```

## Reproduce from source

The QFC stores the hash of the source, not its text.
With the source at hand, `--source` recompiles everything and demands a **byte-identical** file:

```console
$ qf verify contract.qfc --source contract.qfhdl
reproduced: byte-identical QFC regenerated from the source
  recorded    82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
  regenerated 82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
```

This is only possible because compilation is **deterministic**: the same source, with the same tool version, produces the same plan, in the same order, with the same numbers.

## Tamper with the evidence

Suppose someone edits the file to advertise a faster plan.
In `contract.qfc`, replace `"makespan": 1250000` with `"makespan": 1000000`:

<!-- edit: contract.qfc | "makespan": 1250000 | "makespan": 1000000 -->

```console fails
$ qf verify contract.qfc
error: QFC: hash mismatch: recorded 82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9, computed 4d9472b182b5a89513705f86c8ed617850fa12dacee2a90383f072cfa5eb276f
```

The recorded hash does not match the content, and the change is detected.
Undo the edit before going on:

<!-- edit: contract.qfc | "makespan": 1000000 | "makespan": 1250000 -->

```console
$ qf verify contract.qfc
ok: contract.qfc is intact
  deploy      Bell@AdaptiveLine
  built by    qf-hdl 0.1.0
  verifier    verified
  sha-256     82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
```

> **Integrity is not authenticity.** Whoever edits the file can recompute the hash.
> The hash proves the file is consistent with itself; to prove it came from this source, use `--source`, which redoes the compilation.

## Exercise

Change the source, not the QFC: in `contract.qfhdl`, replace `duration cx = 100ns;` with `duration cx = 90ns;`.
Does the new source still reproduce the old QFC?

<!-- edit: contract.qfhdl | duration cx = 100ns; | duration cx = 90ns; -->

<details>
<summary>Answer</summary>

No. The file is intact, but it describes a different source:

```console fails
$ qf verify contract.qfc --source contract.qfhdl
not reproduced: the regenerated QFC differs
  the source differs from the one recorded
  sections that differ: fabric, plan, source, verification
  recorded    82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
  regenerated afcc61ffbae95c9c75dc35ab1e89e03ed375c15a082d40445f454f15740b7164
```

The tool says which sections changed: the fabric (another duration), the plan (another latency), the source and the verification.
In a paper, publishing the QFC together with the source lets any reader run this same check.

</details>

## Summary

- `qf build` writes a sealed QFC with the plan, the metrics, the quality and the verification.
- `qf verify FILE.qfc` checks integrity; `--source` recompiles and demands identical bytes.
- Compilation is deterministic, and times are integer picoseconds.
- Integrity (hash) is not authenticity: the strong proof is reproducing from the source.
