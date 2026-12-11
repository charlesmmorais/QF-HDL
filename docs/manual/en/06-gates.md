# 6. Gates

[Contents](README.md) · Previous: [Unitary blocks and adjoint](05-unitaries-and-adjoint.md) · Next: [Measurement and control](07-measurement-and-control.md)

The QF-HDL core has a fixed set of gates. Their names are reserved words; user-defined parameterized gates are outside the core, and compositions are written as `unitary` blocks.

## Syntax

```ebnf
gate        = gate_name , [ "(" , expr , { "," , expr } , ")" ] ,
              operand , { "," , operand } , ";" ;
gate_name   = "h" | "x" | "y" | "z" | "s" | "t" | "rx" | "ry" |
              "rz" | "cx" | "cz" | "swap" | "reset" ;
```

## Standard set

Matrices use the computational basis; in a two-qubit gate, the first operand is the left factor, in the order |00⟩, |01⟩, |10⟩, |11⟩. Rotations follow the convention R_a(θ) = exp(−iθσ_a/2), with θ in radians.

| Gate | Operands | Parameters | Matrix |
|---|---|---|---|
| `h` | 1 | — | (1/√2) [[1, 1], [1, −1]] |
| `x` | 1 | — | [[0, 1], [1, 0]] |
| `y` | 1 | — | [[0, −i], [i, 0]] |
| `z` | 1 | — | [[1, 0], [0, −1]] |
| `s` | 1 | — | [[1, 0], [0, i]] |
| `t` | 1 | — | [[1, 0], [0, e^(iπ/4)]] |
| `rx(θ)` | 1 | 1 | [[cos(θ/2), −i·sin(θ/2)], [−i·sin(θ/2), cos(θ/2)]] |
| `ry(θ)` | 1 | 1 | [[cos(θ/2), −sin(θ/2)], [sin(θ/2), cos(θ/2)]] |
| `rz(θ)` | 1 | 1 | [[e^(−iθ/2), 0], [0, e^(iθ/2)]] |
| `cx` | 2 (control, target) | — | [[1,0,0,0], [0,1,0,0], [0,0,0,1], [0,0,1,0]] |
| `cz` | 2 | — | diag(1, 1, 1, −1) |
| `swap` | 2 | — | [[1,0,0,0], [0,0,1,0], [0,1,0,0], [0,0,0,1]] |
| `reset` | 1 | — | not unitary: takes the qubit to \|0⟩ ([chapter 7](07-measurement-and-control.md#reset)) |

The adjoints S† = diag(1, −i) and T† = diag(1, e^(−iπ/4)) appear as `sdg` and `tdg` in elaborated circuits; in source, they are obtained with `adjoint` ([chapter 5](05-unitaries-and-adjoint.md)).

## Semantics

**Parameters.** Angles are compile-time constant expressions, integer or real, and must be finite: `rz(pi / 4) q;`, `ry(2 * pi / N) q;`. An angle cannot depend on a measurement.

**Operands and broadcasting.** Each operand is a qubit, an array element or a whole array. When there are arrays, the gate is applied element by element: all arrays must have the same size, and a scalar operand is repeated in every application. Thus `h q;` applies H to every element of `q`, `cx a, b;` applies `cx a[i], b[i]`, and `cx ctl, tgt;`, with a scalar `ctl`, applies `cx ctl, tgt[i]` for every i. The operands of each application must be distinct qubits.

**Effect.** Every gate except `reset` has effect U and may appear in `unitary` blocks. `reset` has effect D.

**Fabrics.** In a deployment, each gate must be a native capability of the fabric (`native { h, cx, … }`) or be realizable by the synthesizer; `s` and `t` also cover `sdg` and `tdg` ([chapter 9](09-fabrics.md)).

## Rules and limits

- The number of parameters and operands of each gate is checked semantically, not by the grammar.
- A gate name cannot name a variable, module or block.

## Diagnostics

| Code | When |
|---|---|
| [E1002](17-diagnostics.md#e1002--aliased-operands) | The same qubit in two operands of one application, as in `cx q, q`. |
| [E1010](17-diagnostics.md#e1010--constant-expression-required) | An angle that depends on a measurement. |
| [E1014](17-diagnostics.md#e1014--type-mismatch) | Non-numeric or infinite angle; arrays of different sizes; operand that is not a qubit. |
| [E1015](17-diagnostics.md#e1015--wrong-number-of-operands-or-parameters) | Wrong number of parameters or operands. |

## Example

Broadcasting over arrays and a repeated scalar:

<!-- file: gates.qfhdl -->
```qfhdl
qfhdl 0.1;

module Fanout() -> bit[3] {
    qubit ctl, tgt[3];
    h ctl;
    cx ctl, tgt;
    rz(pi / 2) tgt;
    ry(-pi / 2) tgt[0];
    let m = measure tgt;
    discard ctl;
    discard tgt;
    return m;
}
```

```console
$ qf circuit gates.qfhdl
h ctl;
cx ctl, tgt[0];
cx ctl, tgt[1];
cx ctl, tgt[2];
rz(1.570796) tgt[0];
rz(1.570796) tgt[1];
rz(1.570796) tgt[2];
ry(-1.570796) tgt[0];
m[0] = measure tgt[0];
m[1] = measure tgt[1];
m[2] = measure tgt[2];
discard ctl;
discard tgt[0];
discard tgt[1];
discard tgt[2];
effects: UAMD
```

Arity and repeated operands:

<!-- file: gate-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Wrong() {
    qubit a, b[2], c[3];
    rz a;
    cx a, a;
    cx b, c;
    discard a;
    discard b;
    discard c;
}
```

```console fails
$ qf check gate-errors.qfhdl
error[E1015]: `rz` takes 1 parameter(s), found 0
 --> gate-errors.qfhdl:5:5
  |
5 |     rz a;
  |     ^^^^^ wrong number of parameters
  = rule: §11 arity is semantic

error[E1002]: qubit `a` is used twice in one `cx`
 --> gate-errors.qfhdl:6:11
  |
6 |     cx a, a;
  |        - first use
6 |     cx a, a;
  |           ^ second use
  = note: operands of one operation must be distinct, e.g. control and target of `cx`
  = rule: §6.2 aliasing

error[E1014]: operands of different lengths cannot be broadcast
 --> gate-errors.qfhdl:7:5
  |
7 |     cx b, c;
  |     ^^^^^^^^ array operands must have equal length
  = rule: §11 operands

failed: 3 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- [Unitary blocks and adjoint](05-unitaries-and-adjoint.md).
- Tutorial, [Lesson 2 — Entanglement](../../tutorial/en/02-entanglement.md).

## Specification

- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): gate set and semantic arity.
- Manuscript, [§6.1 State](../../spec/QF-HDL-v0.1-Research-Manuscript.md#61-state): unitary evolution.
