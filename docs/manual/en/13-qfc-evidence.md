# 13. QFC evidence: `qf build`, `qf verify` and reproduction

[Contents](README.md) · Previous: [Independent verifier](12-verifier.md) · Next: [OpenQASM](14-openqasm.md)

A QFC file records a compilation: what was compiled, with which tool and options, the chosen plan, its quality and the verifier's verdict. It is sealed by a hash, so that any change is detected, and it can be reproduced from the source. The name recalls an FPGA *bitstream*, but a QFC is a virtual configuration: it replaces neither hardware calibration nor characterization.

## Semantics

### Contents

A QFC is a JSON object with the schema `qf.qfc.v1` and the members:

| Member | Content |
|---|---|
| `schema` | `qf.qfc.v1`. |
| `tool` | Tool name and version, language and API versions. |
| `source` | Name of the source file, SHA-256 of its exact UTF-8 bytes and size in bytes. The source text is not stored. |
| `deploy` | Identifier `Module@Fabric`, module, fabric, generic arguments and the text of the `deploy` block. |
| `fabric` | Name, definition and hash of the fabric. |
| `ir` | Hash of the elaborated logical circuit. |
| `options` | Synthesis options (placements, policies, size of the Pareto set) and verifier limits. |
| `units` | Units: time in picoseconds; definition of `risk`. |
| `plan` | The chosen plan: physical circuit, initial and final maps, schedule, strategies, assumptions and metrics. |
| `quality` | The quality label ([chapter 11](11-synthesis-results.md)). |
| `lower_bounds`, `exploration`, `objectives` | The lower bounds, what the search covered and the order of the objectives. |
| `verification` | The verifier's report ([chapter 12](12-verifier.md)). |
| `hash` | The seal, described below. |

Times are integer picoseconds (`1150000` = 1.15 µs), and no number in the document depends on the machine: the same source, with the same tool version, produces the same bytes.

### Seal

The `hash` member records the algorithm (`sha-256`), the canonicalization (`rfc8785`), the domain (`qf.qfc.v1`), the excluded member (`hash`) and the value:

```text
value = hex(SHA-256("qf.qfc.v1" ‖ 0x00 ‖ JCS(document ∖ {hash})))
```

That is: the SHA-256 of the ASCII bytes `qf.qfc.v1`, one 0x00 byte and the JCS canonical form (RFC 8785) of the document without its `hash` member. The domain prefix prevents the same hash from validating another kind of document.

### Integrity and reproduction

**`qf verify FILE.qfc`** checks integrity: it reads the document, rejects duplicate keys, non-finite numbers, integers outside ±(2⁵³ − 1) and unknown schemas, recomputes the hash and compares it with the recorded one. Integrity is not authenticity: whoever edits the file can recompute the hash.

**`qf verify FILE.qfc --source SOURCE`** reproduces: it compiles the source again, with the recorded deployment and options, and demands a byte-identical QFC. If it is not, it reports whether the source and the tool version match the recorded ones and which members differ, compared in canonical form.

| Command | JSON schema | Exit code 0 when |
|---|---|---|
| `qf build` | `qf.build.v1` | The verdict is `verified`. |
| `qf verify FILE.qfc` | `qf.integrity.v1` | The file is intact. |
| `qf verify FILE.qfc --source SOURCE` | `qf.reproduce.v1` | The regenerated QFC is identical. |

## Rules and limits

- `qf build` writes the QFC next to the source, with the `.qfc` extension, or at the path given by `-o`; `--no-qfc` writes nothing.
- A QFC is written only when there is a plan and the verdict is not `failed`. An `inconclusive` plan is recorded with its verdict.
- Reproduction requires the same tool version: another version may produce another plan, and the QFC records the version used.

## Diagnostics

An invalid or altered QFC is reported as `error: QFC: …`, with exit code 1; there is no catalog code.

## Example

The deployment of [chapter 10](10-deployments-and-contracts.md):

<!-- file: bell.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, swap, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration swap = 300ns;
    duration measure = 800ns;
    error h = 0.001;
    error cx = 0.01;
    error measure = 0.02;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    require risk <= 0.1;
    prefer minimize latency;
}
```

```console
$ qf build bell.qfhdl
Bell@Line  best found, not proven optimal — best of all 1 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs · risk 0.0716
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ✔ risk <= 0.1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 4
  verifier    verified (15 independent checks)
  wrote       bell.qfc  sha-256 [..]
$ qf verify bell.qfc
ok: bell.qfc is intact
  deploy      Bell@Line
  built by    qf-hdl [..]
  verifier    verified
  sha-256     [..]
$ qf verify bell.qfc --source bell.qfhdl
reproduced: byte-identical QFC regenerated from the source
  recorded    [..]
  regenerated [..]
```

A change to the file, even of a single digit, is detected:

<!-- edit: bell.qfc | "makespan": 1150000 | "makespan": 1000000 -->

```console fails
$ qf verify bell.qfc
error: QFC: hash mismatch: recorded [..], computed [..]
```

With the change undone, a change to the source is detected by reproduction:

<!-- edit: bell.qfc | "makespan": 1000000 | "makespan": 1150000 -->
<!-- edit: bell.qfhdl | duration cx = 100ns; | duration cx = 90ns; -->

```console fails
$ qf verify bell.qfc --source bell.qfhdl
not reproduced: the regenerated QFC differs
  the source differs from the one recorded
  sections that differ: fabric, plan, source, verification
  recorded    [..]
  regenerated [..]
```

## See also

- Tutorial, [Lesson 9 — Evidence and reproducibility](../../tutorial/en/09-evidence.md).
- [CLI](16-cli.md#qf-verify) for the options of `qf verify`.

## Specification

- Manuscript, [§7.3 Transactional reconfiguration and bitstream](../../spec/QF-HDL-v0.1-Research-Manuscript.md#73-transactional-reconfiguration-and-bitstream): normative QFC format of revision 4.
- Manuscript, [§12.4 Compilation evidence](../../spec/QF-HDL-v0.1-Research-Manuscript.md#124-compilation-evidence).
