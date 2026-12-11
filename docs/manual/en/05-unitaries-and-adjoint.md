# 5. Unitary blocks and `adjoint`

[Contents](README.md) · Previous: [Modules](04-modules.md) · Next: [Gates](06-gates.md)

A `unitary` block declares a reusable unitary operation on qubits received as parameters. Being unitary, it admits the inverse form `adjoint`, which the compiler derives automatically.

## Syntax

```ebnf
unitary     = "unitary" , id , "(" , [ params ] , ")" , block ;
```

```ebnf
call        = [ "adjoint" ] , call_expr , ";" ;
```

## Semantics

**Body.** The body of a `unitary` block admits only effect U (unitary evolution, [chapter 8](08-linear-ownership-and-effects.md#effects)): unitary gates, calls to other `unitary` blocks (including `adjoint`), `for` loops, `parallel` blocks, constant `let` bindings and `if` with a constant condition. It admits no allocation, measurement, `discard`, `reset`, `if` on measurement results or calls to modules.

**Parameters.** Only qubits and qubit arrays, in `inout` mode (the default). Classical parameters are outside the core: user-defined parameterized gates do not exist yet. An `in` parameter would transfer the qubit to a block that cannot release it; every call to such a block is therefore rejected. `unitary` blocks have neither generic parameters nor a result.

**Use.** A `unitary` block is called from a module or from another unitary block, as a statement: `Prepare(q);`. It is not an entry point: `qf circuit` and `qf run` elaborate modules only.

**Adjoint.** `adjoint U(args);` applies U†. The compiler expands the body of U and emits the gates in reverse order, each replaced by its adjoint:

| Gate | Adjoint |
|---|---|
| `h`, `x`, `y`, `z`, `cx`, `cz`, `swap` | the gate itself |
| `s` | `sdg` (S†) |
| `t` | `tdg` (T†) |
| `rx(θ)`, `ry(θ)`, `rz(θ)` | the same rotation with `-θ` |

`sdg` and `tdg` appear in elaborated circuits and in exports, but are not written in source: they are obtained with `adjoint`. `adjoint` applied to a module is rejected, because measurement, `reset`, loss and discard are not invertible in general.

## Rules and limits

- Recursion between unitary blocks is rejected, as between modules.
- `adjoint` appears only in calls used as statements, never in `let`.
- A `unitary` block is checked on its own, even if it is never called.

## Diagnostics

| Code | When |
|---|---|
| [E1003](17-diagnostics.md#e1003--adjoint-of-a-non-unitary-operation) | `adjoint` applied to a module. |
| [E1005](17-diagnostics.md#e1005--qubit-never-released) | Call to a block with an `in` parameter. |
| [E1007](17-diagnostics.md#e1007--recursive-call) | Recursive call. |
| [E1018](17-diagnostics.md#e1018--classical-parameter-outside-the-core) | `bit`, `uint` or `bool` parameter in a `unitary` block. |
| [E1019](17-diagnostics.md#e1019--effect-not-allowed-in-unitary) | Allocation, measurement, `discard`, `reset`, classical control or a module call inside `unitary`. |

## Example

The adjoint undoes the preparation; the ideal output is always `00`:

<!-- file: echo.qfhdl -->
```qfhdl
qfhdl 0.1;

unitary Prepare(qubit[2] q) {
    h q[0];
    s q[0];
    rx(pi / 3) q[1];
    t q[1];
    cx q[0], q[1];
}

module Echo() -> bit[2] {
    qubit q[2];
    Prepare(q);
    adjoint Prepare(q);
    let m = measure q;
    discard q;
    return m;
}
```

```console
$ qf circuit echo.qfhdl
h q[0];
s q[0];
rx(1.047198) q[1];
t q[1];
cx q[0], q[1];
cx q[0], q[1];
tdg q[1];
rx(-1.047198) q[1];
sdg q[0];
h q[0];
m[0] = measure q[0];
m[1] = measure q[1];
discard q[0];
discard q[1];
effects: UAMD
$ qf run echo.qfhdl --shots 100
outcome m[0] m[1]  100 shots, seed 85961500
  00      100  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

Forbidden effects and `adjoint` of a module:

<!-- file: not-unitary.qfhdl -->
```qfhdl
qfhdl 0.1;

unitary Bad(qubit q, bit b) {
    reset q;
    let m = measure q;
}

module Coin() -> bit {
    qubit q;
    h q;
    let m = measure q;
    discard q;
    return m;
}

module Main() {
    adjoint Coin();
}
```

```console fails
$ qf check not-unitary.qfhdl
error[E1018]: classical parameters of `unitary` blocks are not part of the core
 --> not-unitary.qfhdl:3:22
  |
3 | unitary Bad(qubit q, bit b) {
  |                      ^^^^^ user-defined parameterized gates are outside the initial core
  = rule: §11

error[E1019]: reset is not allowed in `unitary Bad`
 --> not-unitary.qfhdl:4:5
  |
3 | unitary Bad(qubit q, bit b) {
  |         --- declared `unitary` here
4 |     reset q;
  |     ^^^^^^^^ effect D (discard_or_reset)
  = note: a `unitary` block admits only effect U
  = rule: §6.2 effects

error[E1019]: measurement is not allowed in `unitary Bad`
 --> not-unitary.qfhdl:5:5
  |
3 | unitary Bad(qubit q, bit b) {
  |         --- declared `unitary` here
5 |     let m = measure q;
  |     ^^^^^^^^^^^^^^^^^^ effect M (measure)
  = note: a `unitary` block admits only effect U
  = rule: §6.2 effects

error[E1003]: `adjoint` requires a `unitary`, but `Coin` is a `module`
  --> not-unitary.qfhdl:17:13
   |
 8 | module Coin() -> bit {
   |        ---- declared as `module` here
17 |     adjoint Coin();
   |             ^^^^ not unitary
   = note: measurement, reset, loss and discard are not invertible in general
   = rule: §5.4, §6.2

failed: 4 error(s), 0 warning(s); 3 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- [Gates](06-gates.md) for the matrices of the gates and of their adjoints.
- Tutorial, [Lesson 5 — Unitaries and generics](../../tutorial/en/05-unitaries-and-generics.md).

## Specification

- Manuscript, [§5.4 Hierarchy and reversibility](../../spec/QF-HDL-v0.1-Research-Manuscript.md#54-hierarchy-and-reversibility).
- Manuscript, [§6.2 Linear ownership](../../spec/QF-HDL-v0.1-Research-Manuscript.md#62-linear-ownership): effects admitted in `unitary`.
