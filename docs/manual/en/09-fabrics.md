# 9. Fabrics (`fabric`)

[Contents](README.md) · Previous: [Linear ownership and effects](08-linear-ownership-and-effects.md) · Next: [Deployments and Synthesis Contracts](10-deployments-and-contracts.md)

A fabric describes the target hardware as a graph G = (V, E): sites, fixed connections, switchable couplers, native capabilities and, optionally, durations and error probabilities. Fabrics execute nothing by themselves: they are the target of deployments.

## Syntax

```ebnf
fabric      = "fabric" , id , "{" , { fabric_item } , "}" ;
fabric_item = "sites" , integer , ";"
            | "connect" , integer , "<->" , integer , ";"
            | "native" , "{" , names , "}" , ";"
            | "switchable" , integer , "<->" , integer ,
              "initially" , ("on" | "off") , ";"
            | "duration" , name , "=" , time_lit , ";"
            | "error" , name , "=" , number , ";" ;
names       = name , { "," , name } ;
```

## Semantics

| Item | Meaning |
|---|---|
| `sites N;` | The fabric has sites 0, 1, …, N − 1. Required and unique. |
| `connect a <-> b;` | A fixed, undirected edge between sites `a` and `b`: allows two-qubit operations between them. |
| `switchable a <-> b initially on;` | A switchable coupler between `a` and `b`, on or off at the start. The synthesizer may reconfigure it; each reconfiguration costs `duration configure`. |
| `native { … };` | Capabilities the fabric realizes directly. May appear more than once; the sets add up. |
| `duration c = t;` | Duration of capability `c`, or of a reconfiguration when `c` is `configure`. |
| `error c = p;` | Error probability of capability `c`, with 0 ≤ p < 1. |

**Capabilities.** The names accepted in `native`, `duration` and `error` are the core gates (`h`, `x`, `y`, `z`, `s`, `t`, `rx`, `ry`, `rz`, `cx`, `cz`, `swap`), `measure` and `reset`; `duration` also accepts `configure`. Capability `s` covers `s` and `sdg`; `t` covers `t` and `tdg`.

**Edges.** An edge is fixed (`connect`) or switchable (`switchable`), never both, and is declared once; `0 <-> 1` and `1 <-> 0` are the same edge. An edge means that interaction is possible, not that the qubits are entangled.

**Durations.** Times are converted to integer picoseconds. Durations feed the scheduling and the latency metric of deployments; a fabric without durations is still valid.

**Error probabilities.** `error` declares a datum of the fabric, not a measured calibration. It does not change the ideal simulation (`qf run`). It feeds the `risk` metric of the Synthesis Contract ([chapter 10](10-deployments-and-contracts.md#metrics)).

**Use by deployments.** In a deployment, every operation of the module must have a realization on the fabric: it must be native or decomposed by the synthesizer into native capabilities; a two-qubit operation must, in addition, occur between connected sites, directly or through routing. Diagnostics E2001 and E2002 are issued at that stage.

## Rules and limits

- `sites` is between 1 and 4,096.
- Cited sites exist; there are no loops (`2 <-> 2`) and no repeated edges.
- Each `duration c` and each `error c` is declared at most once.
- A duration must be an integer number of picoseconds.

## Diagnostics

| Code | When |
|---|---|
| [E2001](17-diagnostics.md#e2001--interaction-without-viable-realization) | During synthesis: an operation without a realization on the fabric. |
| [E2002](17-diagnostics.md#e2002--coupler-does-not-exist) | During synthesis: reconfiguration of a coupler that does not exist. |
| [E2003](17-diagnostics.md#e2003--invalid-fabric-declaration) | `sites` missing, repeated or out of range; site that does not exist; loop; repeated edge; unknown capability; `duration` or `error` repeated or invalid. |
| [W2004](17-diagnostics.md#w2004--duplicate-capability) | Capability repeated in `native`. |
| [W2005](17-diagnostics.md#w2005--value-for-a-non-native-capability) | `duration` or `error` for a capability the fabric does not offer. |
| [W2006](17-diagnostics.md#w2006--untimed-reconfiguration) | Switchable couplers and durations, but no `duration configure`. |

## Example

The manuscript's `AdaptiveLine` fabric, with a switchable coupler and illustrative, not measured, durations:

<!-- file: fabric.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
    error cx = 0.01;
}
```

```console
$ qf check fabric.qfhdl
ok: 0 error(s), 0 warning(s); 0 callable(s), 1 fabric(s), 0 deployment(s)
```

Warnings do not prevent checking, but point to data that will not be used or that is missing:

<!-- file: fabric-warnings.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric Warned {
    sites 3;
    connect 0 <-> 1;
    switchable 1 <-> 2 initially on;
    native { h, cx, h, measure };
    duration cx = 100ns;
    duration swap = 300ns;
}
```

```console
$ qf check fabric-warnings.qfhdl
warning[W2006]: switchable couplers without `duration configure`
 --> fabric-warnings.qfhdl:3:8
  |
3 | fabric Warned {
  |        ^^^^^^ reconfiguration cannot be timed
  = note: latency contracts that use couplers will be inconclusive (W4002)

warning[W2004]: capability `h` is listed twice
 --> fabric-warnings.qfhdl:7:21
  |
7 |     native { h, cx, h, measure };
  |                     ^ duplicate

warning[W2005]: `swap` is not native to this fabric
 --> fabric-warnings.qfhdl:9:5
  |
9 |     duration swap = 300ns;
  |     ^^^^^^^^^^^^^^^^^^^^^^ the value is never used
  = note: add it to `native { … }` or remove this line

ok: 0 error(s), 3 warning(s); 0 callable(s), 1 fabric(s), 0 deployment(s)
```

Invalid declarations:

<!-- file: fabric-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

fabric Broken {
    sites 3;
    connect 0 <-> 3;
    connect 1 <-> 1;
    connect 0 <-> 1;
    switchable 1 <-> 0 initially off;
    native { h, cnot };
    duration h = 0.0001ns;
    error h = 1.5;
}
```

```console fails
$ qf check fabric-errors.qfhdl
error[E2003]: site 3 does not exist (fabric has 3 sites)
 --> fabric-errors.qfhdl:5:19
  |
5 |     connect 0 <-> 3;
  |                   ^ valid sites are 0 to 2
  = rule: §7.1 fabric declaration

error[E2003]: an edge cannot connect a site to itself
 --> fabric-errors.qfhdl:6:5
  |
6 |     connect 1 <-> 1;
  |     ^^^^^^^^^^^^^^^^ self-loop
  = rule: §7.1 fabric declaration

error[E2003]: edge 0<->1 is declared more than once
 --> fabric-errors.qfhdl:8:5
  |
7 |     connect 0 <-> 1;
  |     ---------------- first declared here
8 |     switchable 1 <-> 0 initially off;
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ duplicate edge
  = note: an edge is either static (`connect`) or `switchable`, once

error[E2003]: unknown capability `cnot`
 --> fabric-errors.qfhdl:9:17
  |
9 |     native { h, cnot };
  |                 ^^^^ not a core gate, `measure` or `reset`
  = note: known capabilities: h, x, y, z, s, t, rx, ry, rz, cx, cz, swap, measure, reset

error[E2003]: duration is not an integer number of picoseconds
  --> fabric-errors.qfhdl:10:18
   |
10 |     duration h = 0.0001ns;
   |                  ^^^^^^^^ too fine or too large
   = rule: §7.1 fabric declaration

error[E2003]: error probability must be in [0, 1), found `1.5`
  --> fabric-errors.qfhdl:11:15
   |
11 |     error h = 1.5;
   |               ^^^ out of range
   = rule: §7.1 fabric declaration

failed: 6 error(s), 0 warning(s); 0 callable(s), 0 fabric(s), 0 deployment(s)
```

## See also

- Tutorial, [Lesson 7 — Fabrics](../../tutorial/en/07-fabrics.md).

## Specification

- Manuscript, [§7.1 Dynamic fabric](../../spec/QF-HDL-v0.1-Research-Manuscript.md#71-dynamic-fabric).
- Manuscript, [§11 Preliminary grammar](../../spec/QF-HDL-v0.1-Research-Manuscript.md#11-preliminary-grammar): normative decisions (a) and (b) of revision 4.
