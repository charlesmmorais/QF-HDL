# 17. Appendix: diagnostics

[Contents](README.md) · Previous: [CLI](16-cli.md) · Next: [Glossary](18-glossary.md)

This appendix lists every code of the reference implementation's catalog, in catalog order. The title and the explanation of each entry are those printed by `qf explain`; the test suite compares the list with the catalog (`crates/qf-semantics/src/codes.rs`) and fails if a code is missing or a title changes.

`E` codes are errors: they prevent elaboration, synthesis and simulation. `W` codes are warnings: they do not prevent them, but are recorded in the evidence. The first digit gives the area: `E0` syntax, `E1` names, types and ownership, `E2` fabrics, `E3` backends, `E4` deployments and Synthesis Contracts.

`qf explain CODE` prints the explanation of one code; `qf explain` without an argument lists the catalog.

```console
$ qf explain W2006
W2006 — untimed reconfiguration
§7.1 (rev. 4)

The fabric has switchable couplers and durations but no `duration configure`; plans that reconfigure cannot be timed.
```

## Syntax (E0xxx)

### E0001 — syntax error

The source does not match the core grammar of §11. The message names the expected token.

Origin in the manuscript: §11 (rev. 4). See: [chapter 1](01-lexical-structure.md), [chapter 2](02-files-and-version.md), [chapter 3](03-types-and-expressions.md).

### E0002 — unterminated block comment

A `/*` comment is never closed with `*/`.

Origin in the manuscript: §11 (rev. 4). See: [chapter 1](01-lexical-structure.md).

### E0003 — invalid number

A numeric literal has an invalid suffix (only ns, us, ms and s are time units) or is out of range.

Origin in the manuscript: §11 (rev. 4). See: [chapter 1](01-lexical-structure.md), [chapter 3](03-types-and-expressions.md).

### E0004 — unexpected character

A character outside the lexical grammar. Identifiers are ASCII; other text is allowed only in comments.

Origin in the manuscript: §11 (rev. 4). See: [chapter 1](01-lexical-structure.md).

### E0005 — version declaration

Complete files begin with exactly one `qfhdl 0.1;` declaration.

Origin in the manuscript: §11 (rev. 4). See: [chapter 2](02-files-and-version.md).

## Names, types and ownership (E1xxx)

### E1001 — incompatible uses of a linear qubit reference

A qubit was used after its capability ended (discard, transfer with `in`, or return), or consumed twice. Qubit references are linear: they cannot be duplicated or used after transfer. After `let r = M(q);` with `in` parameter, `q` is consumed even when `M` returns that same qubit: only `r` names it.

Origin in the manuscript: §6.2. See: [chapter 8](08-linear-ownership-and-effects.md), [chapter 4](04-modules.md).

### E1002 — aliased operands

The same qubit appears more than once in one operation, e.g. `cx q, q`. Control and target must be distinct.

Origin in the manuscript: §6.2. See: [chapter 8](08-linear-ownership-and-effects.md), [chapter 6](06-gates.md).

### E1003 — adjoint of a non-unitary operation

`adjoint` applies only to `unitary` blocks. Measurement, reset, loss and discard are not invertible in general.

Origin in the manuscript: §6.2. See: [chapter 5](05-unitaries-and-adjoint.md).

### E1004 — branches leave different resources

Mutually exclusive branches must end with compatible ownership: a qubit discarded in one branch must also end in the other.

Origin in the manuscript: §6.2. See: [chapter 7](07-measurement-and-control.md), [chapter 8](08-linear-ownership-and-effects.md).

### E1005 — qubit never released

A qubit reaches the end of its scope alive without `discard` or `return`. Ancillas must be closed explicitly; dropping them silently could affect the joint state. The same holds for a qubit returned by a call: bind it with `let` and release it, never drop it with a bare call statement.

Origin in the manuscript: §6.2 (rev. 4). See: [chapter 8](08-linear-ownership-and-effects.md), [chapter 4](04-modules.md).

### E1006 — overlapping resources in `parallel`

Statements inside `parallel { … }` must act on pairwise distinct qubits.

Origin in the manuscript: §5.5 (rev. 4). See: [chapter 7](07-measurement-and-control.md).

### E1007 — recursive call

Module and unitary calls are inlined during elaboration; recursion has no finite elaboration.

Origin in the manuscript: §11 (rev. 4). See: [chapter 4](04-modules.md), [chapter 5](05-unitaries-and-adjoint.md).

### E1008 — index out of bounds

An index elaborated to a value outside the declared size.

Origin in the manuscript: §11 (rev. 4). See: [chapter 3](03-types-and-expressions.md).

### E1009 — undefined name

The name is not declared in scope.

Origin in the manuscript: §11 (rev. 4). See: [chapter 3](03-types-and-expressions.md), [chapter 4](04-modules.md).

### E1010 — constant expression required

Sizes, indices, loop bounds and gate parameters must be elaborated statically to constants.

Origin in the manuscript: §11 (rev. 4). See: [chapter 3](03-types-and-expressions.md), [chapter 7](07-measurement-and-control.md), [chapter 15](15-limits.md).

### E1011 — invalid `return`

`return` must be the last statement of a module body and match the declared result type; modules without a result type do not return.

Origin in the manuscript: §11 (rev. 4). See: [chapter 4](04-modules.md).

### E1012 — missing `return`

A module with a result type must end with `return`.

Origin in the manuscript: §11 (rev. 4). See: [chapter 4](04-modules.md).

### E1013 — duplicate declaration

A name or port label is declared twice in the same scope.

Origin in the manuscript: §11 (rev. 4). See: [chapter 2](02-files-and-version.md), [chapter 3](03-types-and-expressions.md).

### E1014 — type mismatch

An expression or operand has a type incompatible with its use.

Origin in the manuscript: §11 (rev. 4). See: [chapter 3](03-types-and-expressions.md), [chapter 10](10-deployments-and-contracts.md).

### E1015 — wrong number of operands or parameters

Gate and call arity is checked semantically, not by the grammar, including the generic arguments of a call: a generic module is instantiated explicitly, `Ghz<3>(q)`.

Origin in the manuscript: §11 (rev. 4). See: [chapter 6](06-gates.md), [chapter 4](04-modules.md).

### E1016 — unsupported language version

The core language version is 0.1.

Origin in the manuscript: §11 (rev. 4). See: [chapter 2](02-files-and-version.md).

### E1017 — duplicate port label

Port labels exported with `@port(label)` must be unique per module.

Origin in the manuscript: §7.2 (rev. 4). See: [chapter 4](04-modules.md).

### E1018 — classical parameter outside the core

A classical (`bit`, `uint` or `bool`) parameter has no source of values: a top-level module has no caller to supply it (use a generic `const` parameter instead), and `unitary` blocks take only qubits (user-defined parameterized gates are outside the core). Since revision 6, calls to generic modules and to modules with a result are part of the core: `Ghz<3>(q);` and `let r = Teleport(q);`.

Origin in the manuscript: §11 (rev. 4, narrowed in rev. 6). See: [chapter 4](04-modules.md), [chapter 5](05-unitaries-and-adjoint.md).

### E1019 — effect not allowed in `unitary`

A `unitary` block admits only effect U: no allocation, measurement, discard/reset, classical control, communication, reconfiguration or observation.

Origin in the manuscript: §6.2. See: [chapter 5](05-unitaries-and-adjoint.md), [chapter 8](08-linear-ownership-and-effects.md).

### E1020 — elaboration limit exceeded

Elaboration unrolls `for` loops and inlines calls; it stops after 1048576 steps (statements, loop iterations and operations emitted), so that a short source cannot exhaust time or memory in the checker, the language server or the MCP server. Reduce loop ranges or register sizes, or split the computation.

Origin in the manuscript: §11 (rev. 7). See: [chapter 15](15-limits.md), [chapter 7](07-measurement-and-control.md).

## Fabrics (E2xxx, W2xxx)

### E2001 — interaction without viable realization

The fabric offers no realization for this operation (gate not native and not decomposable, or sites not connected).

Origin in the manuscript: §6.2. See: [chapter 9](09-fabrics.md), [chapter 10](10-deployments-and-contracts.md), [chapter 11](11-synthesis-results.md).

### E2002 — coupler does not exist

A reconfiguration refers to a coupler that the fabric does not declare.

Reserved: the reference implementation does not emit this code yet.

Origin in the manuscript: §6.2. See: [chapter 9](09-fabrics.md).

### E2003 — invalid fabric declaration

Site indices out of range, self-loops, duplicate edges, non-positive site count, or invalid duration/error values.

Origin in the manuscript: §7.1 (rev. 4). See: [chapter 9](09-fabrics.md), [chapter 15](15-limits.md).

### W2004 — duplicate capability

A capability is listed more than once in `native { … }`.

Origin in the manuscript: §7.1 (rev. 4). See: [chapter 9](09-fabrics.md).

### W2005 — value for a non-native capability

A `duration` or `error` refers to a capability the fabric does not offer; the value is never used.

Origin in the manuscript: §7.1 (rev. 4). See: [chapter 9](09-fabrics.md).

### W2006 — untimed reconfiguration

The fabric has switchable couplers and durations but no `duration configure`; plans that reconfigure cannot be timed.

Origin in the manuscript: §7.1 (rev. 4). See: [chapter 9](09-fabrics.md).

## Backends (E3xxx)

### E3001 — amplitude inspection on a physical device

Reading amplitudes (effect O) is available only in simulators.

Reserved: the reference implementation does not emit this code yet.

Origin in the manuscript: §6.2. See: [chapter 8](08-linear-ownership-and-effects.md).

### E3002 — type not supported by the backend

The backend rejects the type instead of converting it silently.

Reserved: the reference implementation does not emit this code yet.

Origin in the manuscript: §6.2.

## Deployments and Synthesis Contracts (E4xxx, W4xxx)

### E4001 — hard constraint violated

The candidate plan provably violates a `require` constraint of the Synthesis Contract.

Origin in the manuscript: §6.2. See: [chapter 10](10-deployments-and-contracts.md), [chapter 11](11-synthesis-results.md).

### W4002 — hard constraint not verifiable

A `require` constraint cannot be checked (missing data or pending proof). The result is inconclusive and is not accepted as a verified plan.

Origin in the manuscript: §6.2. See: [chapter 10](10-deployments-and-contracts.md), [chapter 11](11-synthesis-results.md), [chapter 12](12-verifier.md).

### E4003 — invalid placement

`place` names an unknown port label, an invalid index, a site outside the fabric, or two labels on the same site.

Origin in the manuscript: §6.2. See: [chapter 10](10-deployments-and-contracts.md).

### E4004 — unknown contract metric

`require`/`prefer` refer to a metric the compiler does not define.

Origin in the manuscript: §7.2 (rev. 4). See: [chapter 10](10-deployments-and-contracts.md).

### E4005 — deploy target not found

`deploy` names a module or fabric that is not declared, or generic arguments do not match.

Origin in the manuscript: §7.2 (rev. 4). See: [chapter 10](10-deployments-and-contracts.md).

### E4006 — no plan found

No candidate in the explored search space satisfies the hard constraints. A heuristic search does not prove infeasibility; the message states what was explored.

Origin in the manuscript: §7.2 (rev. 4). See: [chapter 10](10-deployments-and-contracts.md), [chapter 11](11-synthesis-results.md).

## Specification

- Manuscript, [§6.2 Linear ownership](../../spec/QF-HDL-v0.1-Research-Manuscript.md#62-linear-ownership): original diagnostics table and the codes added in revision 4.
