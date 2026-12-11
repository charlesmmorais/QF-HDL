# 7. Measurement, discard, `reset` and control

[Contents](README.md) · Previous: [Gates](06-gates.md) · Next: [Linear ownership and effects](08-linear-ownership-and-effects.md)

This chapter covers the non-unitary statements (`measure`, `discard`, `reset`) and the control structures (`if`, `for`, `parallel`).

## Syntax

```ebnf
stmt        = qdecl | let | gate | call | cond | loop | par | ret | discard ;
```

```ebnf
let         = "let" , id , "=" , ("measure" , operand | call_expr | expr) , ";" ;
cond        = "if" , expr , block , [ "else" , block ] ;
loop        = "for" , id , "in" , expr , ".." , expr , block ;
par         = "parallel" , block ;
discard     = "discard" , operand , ";" ;
```

`reset` has the form of a gate without parameters (`reset q;`), following the `gate` rule of [chapter 6](06-gates.md#syntax).

## Semantics

### `measure`

`let m = measure q;` measures in the Z basis and binds the classical result to `m`. With a qubit or an element, `m` is a `bit`; with an array or a list (`measure [a, b]`), it is a `bit[N]` whose elements follow the order of the operands. Measurement does **not** consume the qubit: it stays alive, in the state conditioned on the outcome, and must still be released. Effect M.

### `discard`

`discard q;` ends the capability over the qubit or array: the qubit is removed from the joint state (partial trace). After the discard, the name cannot be used. Discarding is always explicit: a qubit that reaches the end of its block alive is an error, not an implicit discard, because abandoning an entangled qubit changes the state of the others. Effect D.

### `reset`

`reset q;` takes the qubit to |0⟩ and keeps it alive: ρ′ = |0⟩⟨0| ⊗ Tr_q(ρ). If the qubit was entangled, the others are left in the corresponding reduced state. Effect D; not admitted in `unitary` and not invertible with `adjoint`.

### `if`

The condition is a boolean expression.

- **Constant condition** (compile-time constants only): the chosen branch is elaborated and the other is ignored, at no run-time cost.
- **Run-time condition** (depends on a measurement): both branches are elaborated and the circuit contains a classical branch (effect C); the plan waits for the result before proceeding. Both branches start from the same ownership state and must end compatibly: a qubit ended in one branch must be ended in the other. Qubits allocated inside a branch belong to it.

`else` is optional; without it, the false branch is empty.

### `for`

`for i in a..b { … }` repeats the body for i = a, a + 1, …, b − 1 (half-open range). The bounds are integer compile-time constants; if b ≤ a, the body does not run. The loop is unrolled during elaboration: `i` is a constant in each iteration and may appear in indices, angles and generic arguments.

### `parallel`

`parallel { … }` states that the statements of the block act on pairwise distinct qubits, and the compiler checks that statement. The block does not change the program's result. Actual simultaneous execution also depends on the fabric and on scheduling.

## Rules and limits

- A constant condition must be a `bool`; an integer is not accepted as a condition.
- At run time only integers and booleans exist ([chapter 3](03-types-and-expressions.md#expressions)).
- Loop bounds, like indices, cannot depend on a measurement.

## Diagnostics

| Code | When |
|---|---|
| [E1001](17-diagnostics.md#e1001--incompatible-uses-of-a-linear-qubit-reference) | Use of a qubit after `discard`. |
| [E1004](17-diagnostics.md#e1004--branches-leave-different-resources) | The branches of a run-time `if` end with different resources. |
| [E1006](17-diagnostics.md#e1006--overlapping-resources-in-parallel) | `parallel` statements share a qubit. |
| [E1010](17-diagnostics.md#e1010--constant-expression-required) | Loop bound that depends on a measurement. |
| [E1014](17-diagnostics.md#e1014--type-mismatch) | Constant condition that is not a `bool`; non-integer loop bounds. |
| [E1019](17-diagnostics.md#e1019--effect-not-allowed-in-unitary) | `measure`, `discard`, `reset` or run-time `if` inside `unitary`. |

## Example

Feedback: the first measurement decides a correction, so `q` always ends in 0; `reset` reuses a qubit; `for` and `parallel` prepare an array:

<!-- file: feedback.qfhdl -->
```qfhdl
qfhdl 0.1;

module Feedback() -> bit[3] {
    qubit q, aux, r[2];
    h q;
    let first = measure q;
    if first == 1 {
        x q;
    } else {
        x aux;
    }
    reset aux;
    for i in 0..2 { h r[i]; }
    parallel {
        x r[0];
        z r[1];
    }
    let m = measure [q, aux, r[0]];
    discard q;
    discard aux;
    discard r;
    return m;
}
```

```console
$ qf circuit feedback.qfhdl
h q;
first = measure q;
if (first == 1) {
    x q;
} else {
    x aux;
}
reset aux;
h r[0];
h r[1];
x r[0];
z r[1];
m[0] = measure q;
m[1] = measure aux;
m[2] = measure r[0];
discard q;
discard aux;
discard r[0];
discard r[1];
effects: UAMDC
$ qf run feedback.qfhdl --shots 200
outcome m[0] m[1] m[2]  200 shots, seed 85961500
  000      104  █████████████████████                     exact 0.500000
  001       96  ███████████████████                       exact 0.500000
note: ideal model: no noise, no timing
```

Incompatible branches, overlapping `parallel` and a measured loop bound:

<!-- file: control-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Wrong() {
    qubit a, b;
    let m = measure a;
    if m == 1 { discard b; }
    parallel {
        h a;
        x a;
    }
    for i in 0..m { h a; }
    discard a;
}
```

```console fails
$ qf check control-errors.qfhdl
error[E1004]: branches leave qubit `b` in different states
 --> control-errors.qfhdl:6:5
  |
6 |     if m == 1 { discard b; }
  |     ^^^^^^^^^^^^^^^^^^^^^^^^ the branches of this `if` disagree
6 |     if m == 1 { discard b; }
  |                 ---------- its capability ends here in only one branch
  = note: both branches must end the qubit, or neither
  = rule: §6.2 mutually exclusive branches return compatible resources

error[E1006]: `parallel` statements overlap on qubit `a`
 --> control-errors.qfhdl:9:9
  |
8 |         h a;
  |         ---- and here
9 |         x a;
  |         ^^^^ uses it here
  = rule: §5.5 parallel requires distinct resources

error[E1010]: a loop bound must be a compile-time constant
  --> control-errors.qfhdl:11:17
   |
11 |     for i in 0..m { h a; }
   |                 ^ depends on a measurement result
   = rule: §11: elaborated statically

failed: 3 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- [Linear ownership and effects](08-linear-ownership-and-effects.md).
- Tutorial, [Lesson 4 — Measurement and feedback](../../tutorial/en/04-measurement-and-feedback.md).

## Specification

- Manuscript, [§5.3 Dynamic control](../../spec/QF-HDL-v0.1-Research-Manuscript.md#53-dynamic-control) and [§5.5 Parameterization](../../spec/QF-HDL-v0.1-Research-Manuscript.md#55-parameterization).
- Manuscript, [§6.1 State](../../spec/QF-HDL-v0.1-Research-Manuscript.md#61-state): measurement, reset and discard.
- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): normative decisions (d) and (e).
