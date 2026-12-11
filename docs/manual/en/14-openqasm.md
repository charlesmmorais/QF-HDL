# 14. OpenQASM import and export

[Contents](README.md) · Previous: [QFC evidence](13-qfc-evidence.md) · Next: [Implementation limits](15-limits.md)

`qf import` translates OpenQASM 3.0 or 2.0 programs into QF-HDL; `qf export` translates a QF-HDL module into OpenQASM 3.0. Translation never fails silently: what has no equivalent is recorded in a report or rejected with the line and a hint.

## Translation report

Each translation produces a report, printed after the translated text (or alone, with `--output`), with entries of two levels:

| Level | Meaning |
|---|---|
| `info` | Meaning was preserved; the entry explains a change of form, such as a decomposition that is exact up to global phase. |
| `loss` | Something was dropped or changed meaning; the entry says what and why. |

A construct that cannot be translated faithfully ends the command with an error (exit code 1), which gives the line and column and, when possible, a hint.

## Import

**Accepted.** Register declarations (`qubit`/`bit` and `qreg`/`creg`); the gates of `stdgates.inc` and `qelib1.inc` and the OpenQASM 2 primitives `U` and `CX`; user `gate` definitions, expanded; the `inv @` modifier; broadcasting over registers; `measure` in both syntaxes (`c = measure q;` and `measure q -> c;`); `reset`; `barrier`; `gphase`; `if`/`else` on classical bits.

**Standard gates.** `id`, `i`, `h`, `x`, `y`, `z`, `s`, `sdg`, `t`, `tdg`, `sx`, `sxdg`, `rx`, `ry`, `rz`, `p`, `phase`, `u1`, `u2`, `u3`, `u`, `U`, `cx`, `CX`, `cnot`, `cy`, `cz`, `ch`, `swap`, `crx`, `cry`, `crz`, `cp`, `cphase`, `cu1`, `rzz`, `ccx`, `toffoli`, `cswap`, `fredkin`. Those outside the core are realized by core gates; `p`, `phase`, `u1`, `u2`, `u3`, `u`, `U`, `sx`, `sxdg`, `cp`, `cphase` and `cu1`, as well as `sdg` and `tdg` written as `rz`, are identical up to global phase, and the report says so.

**Rejected, with the line and a hint.** Subroutines (`def`, `return`), pulse-level calibrations (`defcal`, `cal`), opaque gates, loops (`for`, `while`, `break`, `continue`), `switch`, `extern` functions, aliases (`let`), classical computation (`const`, `int`, `uint`, `float`, `angle`, `bool`, `complex`, `array`), timing (`duration`, `stretch`, `delay`, `box`), run-time inputs (`input`) and other modifiers.

**Dropped with a record.** `barrier` has no semantics in QF-HDL, which schedules from data dependencies.

**Result.** A module without parameters whose result, when the program declares bits, is the array of all classical bits; every qubit is released at the end. The module name comes from `--module` or from the file name in PascalCase (`bell_pair.qasm` gives `BellPair`; a name that would start with a digit gets the prefix `M`).

**Limits.** Registers of up to 65,536 elements; `gate` definitions nested up to 64 levels.

## Logical export

`qf export file.qfhdl [--module M] [--args …]` elaborates the module and writes it as OpenQASM 3.0 with `stdgates.inc`. Qubits form a register `q` and bits a register `c`; comments at the top relate each index to the QF-HDL name and to the `@port` label.

| QF-HDL | OpenQASM 3 | Report |
|---|---|---|
| core gates, `sdg`, `tdg` | the same `stdgates.inc` gate | — |
| `measure` | `c[i] = measure q[j];` | — |
| `reset` | `reset q[j];` | — |
| run-time `if` | `if (…) { … } else { … }` | — |
| `discard` | comment `// discard q[j]` | `info`: there is no equivalent statement; the qubit is left idle. |
| allocation in \|0⟩ | declaration `qubit[n] q;` | `info`: OpenQASM 3 leaves the initial state to the implementation; `--reset` emits `reset q;` and makes it explicit. |
| `qubit` parameter of the module | program qubit | `loss`: in OpenQASM, the caller-provided input starts in the implementation's initial state instead. |

## Physical export

`qf export file.qfhdl --deploy M@F` (or `--physical`, when the file has a single deployment) synthesizes the deployment, as `qf build` does, and exports the chosen plan instead of the module: the register `q` has one element per site of the fabric, and the comments at the top relate each index to the site and to the `@port` label. The gates are the plan's native gates, with routing already inserted. No QFC file is written.

Export depends on the independent verifier's verdict ([chapter 12](12-verifier.md)):

| Verdict | Export |
|---|---|
| `verified` | Exported, with the comment `// Physical plan verified by the independent verifier (qf-verify).` |
| `inconclusive` | Exported, with the comment `// Physical plan NOT VERIFIED: …`, which lists the undecided checks, and a `loss` entry in the report. With `--require-verified`, refused: the command ends with exit code 1 and says, for each undecided check, what would make it decidable; in JSON, the error has `kind` `not_verified` and the list `undecided` (`check`, `detail`, `remedy`). |
| `failed` | Refused: the command ends with an error and exit code 1, naming the failed checks. A refuted plan is not exported. |

If synthesis finds no plan, export ends with ``error: `M@F` has no plan to export`` and exit code 2; the diagnostics that explain why are shown by `qf build` ([chapter 11](11-synthesis-results.md)).

## Diagnostics

Import and export use the report and the translation errors described above, not the diagnostics catalog. Logical export elaborates the module before translating it; a module with errors is rejected with the diagnostics of [chapter 17](17-diagnostics.md).

## Example

Import of an OpenQASM 3 program with a gate realized up to global phase and a barrier:

<!-- file: bell_pair.qasm -->
```qasm
OPENQASM 3.0;
include "stdgates.inc";
qubit[2] q;
bit[2] c;
h q[0];
cx q[0], q[1];
p(pi/4) q[1];
barrier q;
c = measure q;
if (c[0]) x q[1];
```

```console
$ qf import bell_pair.qasm --output bell_pair.qfhdl
info: line 7: `p` realized with QF-HDL core gates (identical up to global phase)
info: line 8: `barrier` dropped: QF-HDL schedules from data dependencies; a barrier carries no semantics
$ qf check bell_pair.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
$ qf run bell_pair.qfhdl --shots 100
outcome c0 c1  100 shots, seed 85961500
  00       49  ████████████████████                      exact 0.500000
  11       51  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Loops are outside the core and are rejected:

<!-- file: loop.qasm -->
```qasm
OPENQASM 3.0;
include "stdgates.inc";
qubit q;
for int i in [0:3] { x q; }
```

```console fails
$ qf import loop.qasm
error: 4:1: `for`: loops are outside the QF-HDL core (hint: unroll or compute it before exporting, or keep this part in the host framework)
```

Logical export of a module with an input, an adjoint, feedback and a discard:

<!-- file: export.qfhdl -->
```qfhdl
qfhdl 0.1;

unitary Phase(qubit q) {
    s q;
    t q;
}

module Exported(qubit data) -> bit[2] {
    qubit a;
    h a;
    adjoint Phase(a);
    cx a, data;
    let m = measure [a, data];
    if m[0] { x data; }
    discard a;
    return m;
}
```

```console
$ qf export export.qfhdl --reset
OPENQASM 3.0;
include "stdgates.inc";
// Translation by qf-hdl [..] from `Exported`.
// q[0] = data [caller-provided]
// q[1] = a
qubit[2] q;
bit[2] c; // c[0] = m[0], c[1] = m[1]
reset q;
h q[1];
tdg q[1];
sdg q[1];
cx q[1], q[0];
c[0] = measure q[1];
c[1] = measure q[0];
if (c[0] == 1) {
    x q[0];
}
// discard q[1]
loss: `data` is provided by the caller in QF-HDL; in OpenQASM it is the program qubit q[0] and starts in the implementation's initial state
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
```

Physical export of a verified deployment:

<!-- file: physical.qfhdl -->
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
$ qf export physical.qfhdl --physical
OPENQASM 3.0;
include "stdgates.inc";
// Translation by qf-hdl [..] from `Bell`.
// Physical plan verified by the independent verifier (qf-verify).
// q[0] = s0 (@port ctrl)
// q[1] = s1
// q[2] = s2 (@port target)
qubit[3] q;
bit[2] c; // c[0] = result[0], c[1] = result[1]
h q[0];
cx q[0], q[1];
cx q[1], q[0];
cx q[1], q[2];
c[0] = measure q[1];
c[1] = measure q[2];
// discard q[1]
// discard q[2]
info: QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
```

With `require swaps <= 1`, which the verifier does not decide ([chapter 12](12-verifier.md)), the plan is exported marked as not verified:

<!-- edit: physical.qfhdl | require risk <= 0.1; | require swaps <= 1; -->

```console
$ qf export physical.qfhdl --deploy Bell@Line
OPENQASM 3.0;
include "stdgates.inc";
// Translation by qf-hdl [..] from `Bell`.
// Physical plan NOT VERIFIED: the independent verifier could not decide require swaps <= 1.
// q[0] = s0 (@port ctrl)
// q[1] = s1
// q[2] = s2 (@port target)
qubit[3] q;
bit[2] c; // c[0] = result[0], c[1] = result[1]
h q[0];
cx q[0], q[1];
cx q[1], q[0];
cx q[1], q[2];
c[0] = measure q[1];
c[1] = measure q[2];
// discard q[1]
// discard q[2]
info: QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
loss: the physical plan is NOT VERIFIED: the independent verifier could not decide require swaps <= 1; it carries no verification guarantee
```

With `--require-verified`, the same plan is refused:

```console fails
$ qf export physical.qfhdl --physical --require-verified
error: `Bell@Line`: the verifier could not decide require swaps <= 1; a verified plan was required
  require swaps <= 1: `swaps` is unknown for this plan (routing SWAPs cannot be attributed from the physical plan alone)
    help: the verifier cannot attribute routing SWAPs from the physical plan; constrain `two_qubit_gates` instead
```

## See also

- [CLI](16-cli.md#qf-import) for every option and the JSON outputs.
- [Chapter 10](10-deployments-and-contracts.md) for the deployments exported physically.

## Specification

- Manuscript, [§2.4 OpenQASM 3](../../spec/QF-HDL-v0.1-Research-Manuscript.md#24-openqasm-3--cross-et-al-2022-r04).
- Manuscript, [§7.4 Adaptive Synthesis Engine and state-aware analysis](../../spec/QF-HDL-v0.1-Research-Manuscript.md#74-adaptive-synthesis-engine-and-state-aware-analysis): revision 7 (c), export of the physical plan.
- Manuscript, [§12.2 Backends and real efficiency](../../spec/QF-HDL-v0.1-Research-Manuscript.md#122-backends-and-real-efficiency).
