# 4. Modules, parameters and calls

[Contents](README.md) · Previous: [Types and expressions](03-types-and-expressions.md) · Next: [Unitary blocks and adjoint](05-unitaries-and-adjoint.md)

A module is the unit of computation of QF-HDL: it allocates qubits, applies operations, measures, decides on classical results and returns a result. Modules compose through calls, which elaboration expands in place (inlining).

## Syntax

```ebnf
module      = "module" , id , [ generic ] , "(" , [ params ] , ")" ,
              [ "->" , type ] , block ;
generic     = "<" , const_param , { "," , const_param } , ">" ;
const_param = "const" , id , ":" , "uint" ;
params      = param , { "," , param } ;
param       = [ "in" | "inout" ] , type , id ;
block       = "{" , { stmt } , "}" ;
```

```ebnf
qdecl       = "qubit" , var , { "," , var } , ";" ;
var         = id , [ "[" , expr , "]" ] , [ "@" , "port" , "(" , id , ")" ] ;
```

```ebnf
let         = "let" , id , "=" , ("measure" , operand | call_expr | expr) , ";" ;
call        = [ "adjoint" ] , call_expr , ";" ;
call_expr   = id , [ generic_args ] , "(" , [ operands ] , ")" ;
generic_arg = integer | id ;
generic_args = "<" , generic_arg , { "," , generic_arg } , ">" ;
ret         = "return" , operand , ";" ;
operands    = operand , { "," , operand } ;
operand     = indexed_id | "[" , operands , "]" ;
indexed_id  = id , [ "[" , expr , "]" ] ;
```

## Semantics

### Allocation and port labels

`qubit a, b[3];` allocates a qubit `a` and an array `b` of three qubits, all in state |0⟩. Each allocated qubit belongs to the block that declared it and must be released with `discard` or transferred with `return` before the end of that block ([chapter 8](08-linear-ownership-and-effects.md)).

`@port(label)` exports a stable identity of the qubit for deployments: the `place` directive refers to the label, never to the local name, which may change without breaking the deployment. In an array, the elements are `label[0]`, `label[1]`, …. Labels are unique per module. A label neither makes the qubit public at run time nor clones it.

### Parameters

| Mode | Type | Meaning |
|---|---|---|
| `inout` (default for qubits) | `qubit`, `qubit[N]` | Exclusive access during the call; the qubit returns to the caller. The callee cannot end it. |
| `in` | `qubit`, `qubit[N]` | Ownership transfer: the callee must release it (`discard`) or return it (`return`). After the call, the caller's name no longer exists. |
| — | `bit`, `bit[N]` | A measurement result of the caller; the argument is a name. |
| — | `uint`, `bool` | A compile-time constant of the caller; the argument is a name. |

Classical parameters exist only in modules called by other modules. A top-level module, that is, the one that `qf run`, `qf circuit` or a deployment elaborates directly, has nobody to supply these values: use a generic parameter. The `qubit` parameters of a top-level module are inputs provided by the environment; the simulator starts them in |0⟩.

### Generic parameters

`module M<const N: uint, const K: uint>(…)` declares compile-time constants. They may size arrays, parameters and the result type, and bound loops. At the top level they come from `--args` on the command line or from the deployment's arguments (`deploy M<3> on …`). In a call, they are instantiated explicitly, in declaration order: `M<3, 2>(q);` or `M<N, 2>(q);`. Each argument is an integer literal or the name of a constant of the caller. There is no inference from the size of the arguments.

### Result and `return`

`-> bit`, `-> bit[N]`, `-> qubit` and `-> qubit[N]` declare the result. `return` is the last statement of the body and returns a name, an element or an ordered list (`return [a, b];`), whose size must match the declared one. Returning qubits transfers their ownership to the caller. A module without a result type has no `return`. There is no `return measure …`: measure, release, then return the bit.

### Calls

`M(args);` calls a module as a statement; `let r = M(args);` calls a module with a result and binds the returned value. The call is expanded in place during elaboration; the called body does not see the caller's names, only the arguments. Qubits allocated by the callee appear in the circuit prefixed by its name, as in `Fresh.a`.

- A `qubit` result is a new reference owned by the scope that receives it: it must be released or returned, even when the module returns the very qubit it received with `in`. In that case the old name is consumed and only `r` designates the qubit.
- Calling a module with a `qubit` result as a statement would lose the qubit: it is an error. A `bit` result may be ignored.
- `let r = M(…)` requires `M` to declare a result. `unitary` blocks return no value; that is why `adjoint` does not appear in `let`.

## Rules and limits

- Recursion, direct or indirect, is rejected: expansion would not terminate.
- The number of arguments and of generic arguments is checked.
- The sizes of quantum arguments must match those of the parameters, computed with the instantiated constants.
- The same qubit cannot be passed twice in one call.
- A declared array has at most 4,096 elements.

## Diagnostics

| Code | When |
|---|---|
| [E1001](17-diagnostics.md#e1001--incompatible-uses-of-a-linear-qubit-reference) | Use of the caller's name after an `in` transfer; `inout` ended by the callee. |
| [E1002](17-diagnostics.md#e1002--aliased-operands) | The same qubit passed in two arguments. |
| [E1005](17-diagnostics.md#e1005--qubit-never-released) | `in` parameter never released; `qubit` result dropped by a call used as a statement. |
| [E1007](17-diagnostics.md#e1007--recursive-call) | Recursive call. |
| [E1009](17-diagnostics.md#e1009--undefined-name) | Module or unitary block that does not exist. |
| [E1011](17-diagnostics.md#e1011--invalid-return) | `return` not last, in a module without a result, or of the wrong size. |
| [E1012](17-diagnostics.md#e1012--missing-return) | Module with a result and no `return`. |
| [E1014](17-diagnostics.md#e1014--type-mismatch) | Argument of the wrong size or type; `let` of a call without a result; `uint` or `bool` result. |
| [E1015](17-diagnostics.md#e1015--wrong-number-of-operands-or-parameters) | Wrong number of arguments or of generic arguments. |
| [E1017](17-diagnostics.md#e1017--duplicate-port-label) | Repeated `@port` label. |
| [E1018](17-diagnostics.md#e1018--classical-parameter-outside-the-core) | Classical parameter in a top-level module. |

## Example

A generic module with an `inout` parameter, a module that returns a fresh qubit and another that receives it with `in`:

<!-- file: modules.qfhdl -->
```qfhdl
qfhdl 0.1;

module Entangle<const N: uint>(inout qubit[N] reg) {
    h reg[0];
    for i in 1..N { cx reg[0], reg[i]; }
}

module Fresh() -> qubit {
    qubit a;
    x a;
    return a;
}

module Close(in qubit q) -> bit {
    let b = measure q;
    discard q;
    return b;
}

module Main<const N: uint>() -> bit[N] {
    qubit data[N] @port(data);
    Entangle<N>(data);
    let m = measure data;
    discard data;
    let f = Fresh();
    let flag = Close(f);
    return m;
}
```

```console
$ qf circuit modules.qfhdl --module Main --args 3
h data[0];
cx data[0], data[1];
cx data[0], data[2];
m[0] = measure data[0];
m[1] = measure data[1];
m[2] = measure data[2];
discard data[0];
discard data[1];
discard data[2];
x Fresh.a;
b = measure Fresh.a;
discard Fresh.a;
effects: UAMD
$ qf run modules.qfhdl --module Main --args 3 --shots 200
outcome m[0] m[1] m[2]  200 shots, seed 85961500
  000      104  █████████████████████                     exact 0.500000
  111       96  ███████████████████                       exact 0.500000
note: ideal model: no noise, no timing
```

Three common errors: the returned qubit is ignored, the generic module is called without instantiation, and the transferred name is reused:

<!-- file: call-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Fresh() -> qubit {
    qubit a;
    return a;
}

module Close(in qubit q) {
    discard q;
}

module Entangle<const N: uint>(qubit[N] reg) {
    h reg[0];
}

module Main() {
    Fresh();
    qubit q[2];
    Entangle(q);
    Close(q[0]);
    x q[0];
    discard q[1];
}
```

```console fails
$ qf check call-errors.qfhdl
error[E1005]: the qubit returned by `Fresh` is never released
  --> call-errors.qfhdl:17:5
   |
17 |     Fresh();
   |     ^^^^^^^ result dropped here
   = note: bind it with `let` and close it with `discard` (or transfer it with `return`)
   = rule: §6.2 linear ownership; §11 call results
   = help (not verified): bind the result with `let`

error[E1015]: `Entangle` takes 1 generic argument(s), found 0
  --> call-errors.qfhdl:19:5
   |
12 | module Entangle<const N: uint>(qubit[N] reg) {
   |        -------- declared here
19 |     Entangle(q);
   |     ^^^^^^^^ wrong number of generic arguments
   = note: instantiate it explicitly: `Entangle<N>(…)`
   = rule: §11 call

error[E1001]: use of qubit `q[0]` after it was transferred with `in`
  --> call-errors.qfhdl:21:7
   |
20 |     Close(q[0]);
   |     ------------ transferred with `in` here
21 |     x q[0];
   |       ^^^^ used here
   = note: qubit references are linear: after discard, transfer or return the capability no longer exists
   = rule: §6.2 linear ownership

failed: 3 error(s), 0 warning(s); 4 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- [Linear ownership and effects](08-linear-ownership-and-effects.md) for the release rules.
- Tutorial, [Lesson 5 — Unitaries and generics](../../tutorial/en/05-unitaries-and-generics.md) and [Lesson 6 — Teleportation](../../tutorial/en/06-teleportation.md).

## Specification

- Manuscript, [§5.5 Parameterization](../../spec/QF-HDL-v0.1-Research-Manuscript.md#55-parameterization).
- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): normative decisions of revision 4 (f) and of revision 6 (a)–(e) on calls, results and generic instantiation.
- Manuscript, [§7.2 Synthesis Contract](../../spec/QF-HDL-v0.1-Research-Manuscript.md#72-synthesis-contract) for `@port` and `place`.
