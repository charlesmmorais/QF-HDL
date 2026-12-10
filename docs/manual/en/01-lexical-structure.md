# 1. Lexical structure

[Contents](README.md) · Next: [Files and version](02-files-and-version.md)

This chapter defines how the text of a QF-HDL file is split into lexemes: identifiers, reserved words, numbers, time literals, operators and comments.

## Syntax

```ebnf
id          = /[A-Za-z_][A-Za-z0-9_]*/ ;
name        = /[A-Za-z_][A-Za-z0-9_]*/ ;
integer     = /[0-9]+/ ;
decimal     = /[0-9]+\.[0-9]+/ ;
number      = /[0-9]+(?:\.[0-9]+)?/ ;
time_unit   = /(?:ns|us|ms|s)(?![A-Za-z0-9_])/ ;
```

```ebnf
time_lit    = number , time_unit ;
```

Lexemes between slashes are regular expressions.

## Semantics

**Encoding and whitespace.** A file is UTF-8 text. Spaces, tabs and line breaks separate lexemes and have no other meaning. Outside comments, only ASCII characters are accepted.

**Comments.** `//` starts a comment that runs to the end of the line; `/*` starts a comment that ends at the first `*/`. Block comments do not nest: in `/* a /* b */ c */`, the comment ends after `b`. Comments may contain any UTF-8 text.

**Identifiers.** An identifier starts with an ASCII letter or `_` and continues with letters, digits or `_`. Case is significant: `Bell` and `bell` are different names.

**Reserved words.** The words below cannot be used as identifiers. Gate names are reserved too, so `h`, `x`, `s` and `t` cannot name variables.

| Group | Words |
|---|---|
| Declarations | `qfhdl` `module` `unitary` `fabric` `deploy` `const` `in` `inout` `port` |
| Types | `qubit` `bit` `uint` `bool` |
| Statements | `let` `measure` `adjoint` `if` `else` `for` `parallel` `return` `discard` |
| Gates | `h` `x` `y` `z` `s` `t` `rx` `ry` `rz` `cx` `cz` `swap` `reset` |
| Fabrics | `sites` `connect` `native` `switchable` `initially` `on` `off` `duration` `error` |
| Deployments | `place` `at` `require` `prefer` `minimize` |
| Constants | `pi` `true` `false` |

In a fabric declaration, the `name` rule accepts capability names that are reserved words, as in `duration cx = 100ns;` (chapter [9](09-fabrics.md)).

**Numbers.** An integer is a sequence of decimal digits; a decimal has digits on both sides of the point (`0.5`, never `.5` or `5.`). There is no sign, exponent, digit separator or base other than 10: `-1` is the unary operator `-` applied to `1`. An integer must fit in 64 signed bits.

**Time literals.** A number immediately followed by `ns`, `us`, `ms` or `s` is a time literal; `us` denotes microseconds. The value is converted exactly to an integer number of picoseconds: `1.5us` is 1,500,000 ps. A value that is not an integer number of picoseconds, such as `0.0001ns`, is rejected. The unit is recognized only when it is not followed by a letter, digit or `_`: `5sites` is not a time literal.

**Ranges.** `1..N` reads as `1`, `..`, `N`, never as a decimal.

**Operators and punctuation.** `;` `,` `(` `)` `[` `]` `{` `}` `->` `<->` `..` `@` `:` `=` `==` `!=` `<=` `>=` `<` `>` `&&` `||` `+` `-` `*` `/` `!`. The longest operator always wins: `<->` before `<=` and `<`.

## Rules and limits

- Identifiers are ASCII; text in other languages appears only in comments.
- Block comments must be closed.
- A numeric suffix other than `ns`, `us`, `ms` and `s` (for example `ps`) is rejected.
- Integer literals above 9,223,372,036,854,775,807 are rejected.

## Diagnostics

| Code | When |
|---|---|
| [E0001](17-diagnostics.md#e0001--syntax-error) | A reserved word used as an identifier, or any other sequence outside the grammar. |
| [E0002](17-diagnostics.md#e0002--unterminated-block-comment) | `/*` without `*/`. |
| [E0003](17-diagnostics.md#e0003--invalid-number) | Invalid unit suffix, integer literal too large, time that is not an integer number of picoseconds. |
| [E0004](17-diagnostics.md#e0004--unexpected-character) | A character outside the lexical grammar, such as an accented letter in an identifier. |

## Example

A valid file with both kinds of comment, with non-ASCII text only inside them:

<!-- file: lexical.qfhdl -->
```qfhdl
qfhdl 0.1;

/* ψ, θ = π/4, 50 µs */
// Ação: rz(θ)
module Lexical() -> bit {
    qubit q_0;
    rz(pi / 4) q_0;
    let m = measure q_0;
    discard q_0;
    return m;
}
```

```console
$ qf check lexical.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

A reserved word in place of an identifier, and a unit suffix that does not exist:

<!-- file: reserved.qfhdl -->
```qfhdl
qfhdl 0.1;

module Reserved() -> bit {
    let t = 1ps;
    qubit q;
    let m = measure q;
    discard q;
    return m;
}
```

```console fails
$ qf check reserved.qfhdl
error[E0001]: expected an identifier, found keyword `t`
 --> reserved.qfhdl:4:9
  |
4 |     let t = 1ps;
  |         ^ expected an identifier
  = note: `t` is a reserved word and cannot be used as an identifier
  = rule: §11 grammar

error[E0003]: invalid suffix `ps` on number
 --> reserved.qfhdl:4:14
  |
4 |     let t = 1ps;
  |              ^^ expected a time unit: ns, us, ms or s
  = rule: §11 time_lit

failed: 2 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- [Files and version](02-files-and-version.md) for the structure of a complete file.
- [Types and expressions](03-types-and-expressions.md) for numbers, angles and times in expressions.

## Specification

- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): lexical rules, normative decision (c) on reserved gate names and (b) on times in picoseconds.
