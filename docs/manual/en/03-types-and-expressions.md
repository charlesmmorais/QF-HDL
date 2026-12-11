# 3. Types and expressions

[Contents](README.md) · Previous: [Files and version](02-files-and-version.md) · Next: [Modules](04-modules.md)

QF-HDL distinguishes linear quantum resources (`qubit`) from classical values that may be copied (`bit`, `uint`, `bool`, reals and times). Classical expressions are evaluated during elaboration when they depend only on constants, or at run time when they depend on measurement results.

## Syntax

```ebnf
type        = ("qubit" | "bit" | "uint" | "bool") ,
              [ "[" , expr , "]" ] ;
```

```ebnf
expr        = disjunction ;
disjunction = conjunction , { "||" , conjunction } ;
conjunction = comparison , { "&&" , comparison } ;
comparison  = additive , [ ("==" | "!=" | "<=" | ">=" | "<" | ">") , additive ] ;
additive    = product , { ("+" | "-") , product } ;
product     = unary , { ("*" | "/") , unary } ;
unary       = ("-" | "!") , unary | primary ;
primary     = time_lit | number | "pi" | "true" | "false" |
              indexed_id | "(" , expr , ")" ;
```

## Types

| Type | Values | Where it appears |
|---|---|---|
| `qubit`, `qubit[N]` | Linear reference to a qubit or to an array of N qubits. Has no classical value. | `qubit q;`, parameters, module result. |
| `bit`, `bit[N]` | Z-basis measurement result (0 or 1); an array reads as an unsigned integer. | `let m = measure q;`, parameters, module result. |
| `uint` | Non-negative integer, a compile-time constant. | Generic parameters `const N: uint`; parameters of called modules. |
| `bool` | `true` or `false`. | Conditions; parameters of called modules. |
| real | Floating-point real number (no keyword). | Gate angles: `rz(pi / 4) q;`. |
| time | Integer number of picoseconds (no keyword). | Literals `50ns`; fabric durations; contracts. |

Reals and times have no type name: they arise from literals and expressions and cannot be declared as parameters.

**Arrays.** A qubit array is declared with its size after the name, `qubit q[3];`, and a parameter with the size in the type, `qubit[3] q`. The size is a constant expression greater than or equal to 1. Indices start at 0, are constants and are checked during elaboration.

**Bit arrays as integers.** In an expression, a reference `m` to a `bit[N]` reads as a little-endian unsigned integer: element 0 is the least significant bit. Thus `m == 2` tests `m[1] = 1` and `m[0] = 0`. An element `m[i]` is a bit, usable directly as a condition.

## Expressions

**Precedence**, from strongest to weakest: primaries and parentheses; unary `-` and `!`; `*` and `/`; `+` and `-`; comparisons; `&&`; `||`. Binary operators associate to the left. Comparisons do not chain: `a < b < c` is an error, write `a < b && b < c`. `&&` and `||` short-circuit.

**Compile-time constants.** An expression that uses only literals, `pi`, `true`, `false`, generic constants, loop variables and constant `let` bindings is computed during elaboration. Sizes, indices, loop bounds, generic arguments and gate parameters must be constants.

| Operation | Operands | Result |
|---|---|---|
| `+` `-` `*` | integers | integer; 64-bit overflow is an error |
| `/` | integers | integer if the division is exact (`6 / 2` is `3`), real otherwise (`7 / 2` is `3.5`) |
| `+` `-` `*` `/` | integer or real | real |
| `+` `-` | times | time |
| `*` | time and non-negative integer | time |
| `/` | time and positive integer | time, if the division is exact in picoseconds |
| comparisons | two numbers, two times or (`==`, `!=`) two booleans | `bool` |
| `&&` `\|\|` `!` | booleans | `bool` |
| unary `-` | integer or real | same type |

Division by zero and overflow in a constant expression are errors. Times are neither compared nor combined with unitless numbers.

**Run-time values.** An expression that mentions a measurement result is evaluated at run time. At run time only integers and booleans exist: bits, bit arrays read as integers, integer literals and booleans. Combining a real or a time with a measurement result is an error. Run-time expressions serve `if` conditions and `let` bindings; they cannot be sizes, indices, loop bounds or angles.

**`let` bindings.** `let name = expr;` creates an immutable binding; there is no assignment. An inner block may declare a name of the outer block again, hiding it until the end of the block; declaring the same name twice in the same block is an error.

**Qubits are not values.** A qubit cannot appear in an expression: measure it first (`let m = measure q;`).

## Diagnostics

| Code | When |
|---|---|
| [E0001](17-diagnostics.md#e0001--syntax-error) | Chained comparisons; malformed expression. |
| [E0003](17-diagnostics.md#e0003--invalid-number) | Integer literal outside the 64-bit range. |
| [E1008](17-diagnostics.md#e1008--index-out-of-bounds) | Index outside the declared size. |
| [E1009](17-diagnostics.md#e1009--undefined-name) | Name not declared in scope. |
| [E1010](17-diagnostics.md#e1010--constant-expression-required) | Size, index, bound or parameter that depends on a measurement; division by zero; overflow; array above the elaboration limit. |
| [E1013](17-diagnostics.md#e1013--duplicate-declaration) | Name declared twice in the same block. |
| [E1014](17-diagnostics.md#e1014--type-mismatch) | Operator applied to incompatible types; qubit used as a value; array of size 0; real combined with a measurement. |

## Example

Constants, angles and times during elaboration; a bit array read as an integer at run time:

<!-- file: types.qfhdl -->
```qfhdl
qfhdl 0.1;

module Types<const N: uint>() -> bit {
    let theta = pi / N;
    let window = 2 * 50ns + 1.5us;
    qubit data[N], flag;
    x data[N - 1];
    rz(theta) data[0];
    let m = measure data;
    if m == 2 && m[0] == 0 { x flag; }
    let result = measure flag;
    discard data;
    discard flag;
    return result;
}
```

```console
$ qf circuit types.qfhdl --args 2
x data[1];
rz(1.570796) data[0];
m[0] = measure data[0];
m[1] = measure data[1];
if (([m[0], m[1]] == 2) && (m[0] == 0)) {
    x flag;
}
result = measure flag;
discard data[0];
discard data[1];
discard flag;
effects: UAMDC
$ qf run types.qfhdl --args 2 --shots 100
outcome result  100 shots, seed 85961500
  1      100  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

Times are not compared with unitless numbers, and reals do not exist at run time:

<!-- file: bad-types.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bad() -> bit {
    let limit = 10ns > 2;
    qubit q;
    let m = measure q;
    let half = m * 0.5;
    discard q;
    return m;
}
```

```console fails
$ qf check bad-types.qfhdl
error[E1014]: `>` is not defined for time and integer
 --> bad-types.qfhdl:4:17
  |
4 |     let limit = 10ns > 2;
  |                 ^^^^^^^^ type mismatch

error[E1014]: a real cannot be combined with measurement results
 --> bad-types.qfhdl:7:20
  |
7 |     let half = m * 0.5;
  |                    ^^^ only integers and booleans exist at run time
  = rule: §11 classical expressions

failed: 2 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- [Measurement and control](07-measurement-and-control.md) for `measure` and `if`.
- Tutorial, [Lesson 4 — Measurement and feedback](../../tutorial/en/04-measurement-and-feedback.md).

## Specification

- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): precedence, normative decisions (b) on times and (d) on bit arrays.
- Manuscript, [§6.1 State](../../spec/QF-HDL-v0.1-Research-Manuscript.md#61-state): classical values and quantum capabilities.
