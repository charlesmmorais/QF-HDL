# 2. Files and the version declaration

[Contents](README.md) · Previous: [Lexical structure](01-lexical-structure.md) · Next: [Types and expressions](03-types-and-expressions.md)

A complete QF-HDL file is a version declaration followed by declarations of four kinds: modules, unitary blocks, fabrics and deployments.

## Syntax

```ebnf
file        = version , { decl } ;
version     = "qfhdl" , decimal , ";" ;
decl        = module | unitary | fabric | deploy ;
```

## Semantics

**Version.** The file starts with exactly one `qfhdl 0.1;` declaration. The version is compared as text: `0.10` is not `0.1`. This implementation accepts only version 0.1 of the core.

**Declarations.** After the version, declarations may appear in any order and refer to each other regardless of position: a deployment may precede the module and the fabric it names, and a module may call a unitary block declared after it.

| Declaration | Introduces | Chapter |
|---|---|---|
| `module` | A unit of computation, which may allocate, measure and return results. | [4](04-modules.md) |
| `unitary` | A reusable unitary operation, invertible with `adjoint`. | [5](05-unitaries-and-adjoint.md) |
| `fabric` | A hardware model: sites, connections, capabilities, durations and error rates. | [9](09-fabrics.md) |
| `deploy` | The binding of a module to a fabric, with its Synthesis Contract. | [10](10-deployments-and-contracts.md) |

**Namespaces.** Modules and unitary blocks share one namespace (they are the *callables* counted by `qf check`); fabrics have their own. A module and a fabric may therefore share a name, although that rarely helps the reader. Two callables, or two fabrics, with the same name are an error.

**Files and extension.** By convention, source files use the `.qfhdl` extension. There is no inclusion of other files: each file is a complete unit. A file with only the version is valid and empty.

## Rules and limits

- The version declaration is unique and is the first thing in the file, before any declaration (comments and whitespace may precede it).
- The version number is a decimal (`0.1`); an integer such as `1` is a syntax error.
- A version other than `0.1` is a semantic error, not a syntax error: the file is analyzed and its other errors are reported as well.

## Diagnostics

| Code | When |
|---|---|
| [E0001](17-diagnostics.md#e0001--syntax-error) | A version that is not a decimal; a declaration that does not start with `module`, `unitary`, `fabric` or `deploy`. |
| [E0005](17-diagnostics.md#e0005--version-declaration) | Version declaration missing, repeated or not at the start. |
| [E1013](17-diagnostics.md#e1013--duplicate-declaration) | Two callables, or two fabrics, with the same name. |
| [E1016](17-diagnostics.md#e1016--unsupported-language-version) | A version other than `0.1`. |

## Example

The four kinds of declaration, in reverse dependency order:

<!-- file: layout.qfhdl -->
```qfhdl
qfhdl 0.1;

deploy Main on Line {
    require qubits <= 2;
}

module Main() -> bit {
    qubit q;
    Flip(q);
    let m = measure q;
    discard q;
    return m;
}

unitary Flip(qubit q) {
    x q;
}

fabric Line {
    sites 2;
    connect 0 <-> 1;
    native { x, measure };
}
```

```console
$ qf check layout.qfhdl
ok: 0 error(s), 0 warning(s); 2 callable(s), 1 fabric(s), 1 deployment(s)
```

Without the version declaration, the compiler suggests the fix:

<!-- file: no-version.qfhdl -->
```qfhdl
module Empty() {
}
```

```console fails
$ qf check no-version.qfhdl
error[E0005]: missing version declaration
 --> no-version.qfhdl:1:1
  |
1 | module Empty() {
  | ^ expected `qfhdl 0.1;` here
  = note: complete files must begin with a single version declaration
  = rule: §11 file = version, { decl }
  = help (not verified): insert `qfhdl 0.1;`

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

<!-- edit: no-version.qfhdl | module Empty | qfhdl 0.2;\nmodule Empty -->

With an unsupported version:

```console fails
$ qf check no-version.qfhdl
error[E1016]: unsupported language version `0.2`
 --> no-version.qfhdl:1:1
  |
1 | qfhdl 0.2;
  | ^^^^^^^^^ this implementation accepts `qfhdl 0.1;`
  = rule: §11 the core version is 0.1

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- Tutorial, [Lesson 1 — The first qubit](../../tutorial/en/01-first-qubit.md).
- [CLI](16-cli.md#qf-check) for the output of `qf check`.

## Specification

- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar), normative decision (g) of revision 4 on the version.
